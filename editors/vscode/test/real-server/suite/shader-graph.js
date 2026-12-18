"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { BrowserSession, waitFor } = require("../../webview/cdp");
const palettePointer = require("./palette-pointer");

async function graphViews(expected, count = 1) {
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  return waitFor(async () => {
    const targets = await (await fetch("http://127.0.0.1:" + port + "/json/list")).json();
    const views = [];
    for (const target of targets.filter(item => item.type === "iframe" && item.url.startsWith("vscode-webview:"))) {
      const browser = await BrowserSession.connect(target.webSocketDebuggerUrl);
      const contexts = [];
      for (const candidate of browser.contexts.values()) {
        try {
          if (await browser.evaluate("document.title === 'Shader Graph' && Array.from(document.querySelectorAll('.node')).some(n => n.dataset.label === "
              + JSON.stringify(expected) + ")", candidate.id)) contexts.push(candidate.id);
        } catch { /* A replaced webview context. */ }
      }
      if (contexts.length) {
        views.push({ browser, evaluate: expression => browser.evaluate(expression, contexts.at(-1)) });
      } else browser.dispose();
    }
    if (views.length >= count) return views;
    for (const view of views) view.browser.dispose();
  }, count + " Shader Graph view(s) containing " + expected, 16000);
}

async function replace(document, oldText, newText) {
  const start = document.getText().indexOf(oldText);
  assert(start !== -1, "missing shader text " + oldText);
  const edit = new vscode.WorkspaceEdit();
  edit.replace(document.uri, new vscode.Range(document.positionAt(start), document.positionAt(start + oldText.length)), newText);
  assert(await vscode.workspace.applyEdit(edit));
}

async function clickNode(view, text, kind = "number_literal") {
  await waitFor(() => view.evaluate(`(() => {
    const node = Array.from(document.querySelectorAll('.node[data-kind=${kind}]'))
      .find(node => node.dataset.label === ${JSON.stringify(text)});
    if (!node || document.getElementById("status").textContent.includes("Updating")) return false;
    node.click();
    return true;
  })()`), "select current " + text + " node");
  await waitFor(() => view.evaluate("document.querySelector('.node[aria-pressed=true]')?.dataset.label === "
    + JSON.stringify(text)), "selection reflects " + text);
}

async function contains(view, text) {
  return view.evaluate("Array.from(document.querySelectorAll('.node')).some(n => n.dataset.label === " + JSON.stringify(text) + ")");
}

async function openReference(reference, asset, column = vscode.ViewColumn.One) {
  const editor = await vscode.window.showTextDocument(reference, { viewColumn: column, preview: false });
  const position = reference.positionAt(reference.getText().indexOf(asset) + 2);
  editor.selection = new vscode.Selection(position, position);
  await waitFor(async () => {
    const locations = await vscode.commands.executeCommand("vscode.executeDefinitionProvider", reference.uri, position);
    return locations?.some(location => (location.targetUri || location.uri).path.endsWith("/" + asset));
  }, "Tua resolves the Luau shader reference " + asset, 15000);
  await vscode.commands.executeCommand("tua.openShaderGraph");
}

async function captureEvidence(wave, output = process.env.TUA_TEST_SHADER_SCREENSHOT) {
  if (!output) return;
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  await vscode.commands.executeCommand("notifications.clearAll");
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const targets = await (await fetch("http://127.0.0.1:" + port + "/json/list")).json();
  const window = targets.find(target => target.type === "page" && target.url.includes("workbench"));
  assert(window, "the installed VS Code workbench should have a screenshot target");
  const browser = await BrowserSession.connect(window.webSocketDebuggerUrl);
  try {
    const screenshot = await browser.send("Page.captureScreenshot", { format: "png" });
    await fs.writeFile(output, Buffer.from(screenshot.data, "base64"));
  } finally {
    browser.dispose();
  }
}

async function editValue(view, oldValue, nextValue, key) {
  await waitFor(() => view.evaluate(`(() => {
    const field = Array.from(document.querySelectorAll(".node .scalar")).find(item => item.value === ${JSON.stringify(oldValue)});
    if (!field) return false;
    field.focus();
    return document.activeElement === field;
  })()`), "focused node field " + oldValue);
  await view.evaluate(`(() => {
    const field = Array.from(document.querySelectorAll(".node .scalar")).find(item => item.value === ${JSON.stringify(oldValue)});
    field.focus();
    field.value = ${JSON.stringify(nextValue)};
    field.dispatchEvent(new Event("input", { bubbles: true }));
    if (${JSON.stringify(key)} === "blur") {
      // The captured source editor may still own OS focus. Chromium then
      // changes activeElement without dispatching the iframe's focusout.
      let blurred = false;
      field.addEventListener("focusout", () => { blurred = true; }, { once: true });
      field.blur();
      if (!blurred) field.dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
    } else field.dispatchEvent(new KeyboardEvent("keydown", { key: ${JSON.stringify(key)}, bubbles: true }));
  })()`);
}

async function exercisePorts(view, wave, original, drag) {
  const before = "sin(uv.y * 20.0 + time)";
  const after = "mix(sin(0.5), cos(time), 0.3)";
  const initial = original.toString().replace(before, after);
  await replace(wave, before, after);
  await waitFor(() => view.evaluate(`(() => {
    const sine = document.querySelector('[data-builtin="Sine"]');
    const mix = document.querySelector('[data-builtin="Mix"]');
    return document.querySelectorAll('[data-uniform="time"]').length === 1
      && document.querySelectorAll('.react-flow__edge.uniform').length === 1
      && document.querySelector('[data-builtin="Cosine"] .port span')?.textContent === "Angle"
      && sine?.querySelector(".port input")?.value === "0.5"
      && mix?.querySelector(".out")?.textContent === "Result"
      && [...mix.querySelectorAll(".port span")].map(n => n.textContent).join(",") === "A,B,Factor"
      && !document.querySelector('.node[data-label="0.5"], .node[data-label="time"], .node[data-kind="storage_qualifier"]');
  })()`), "one extern, named function ports and inline literal fields");
  await view.evaluate("document.getElementById('syntax').click()");
  await waitFor(() => view.evaluate("!!document.querySelector('.node[data-kind=storage_qualifier]')"), "raw declaration is available in Syntax");
  await view.evaluate("document.getElementById('syntax').click()");
  await waitFor(() => view.evaluate("!!document.querySelector('[data-builtin=Sine] .scalar')"), "compact ports restored");
  assert.equal(wave.getText(), initial);
  await view.evaluate(`(() => {
    for (const [name, value] of [["Sine", "0.41"], ["Mix", "0.42"]]) {
      const field = document.querySelector("[data-builtin=" + name + "] .port input.scalar");
      field.focus();
      field.value = value;
      field.dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
    }
  })()`);
  const first = initial.replace("sin(0.5)", "sin(0.41)");
  await waitFor(() => wave.getText() === first.replace("cos(time), 0.3", "cos(time), 0.42")
    && contains(view, "mix(sin(0.41), cos(time), 0.42)"), "overlapping inline edits");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  for (const expected of [first, initial]) {
    await vscode.commands.executeCommand("undo");
    await waitFor(() => wave.getText() === expected, "independent undo for each inline field");
  }
  await waitFor(() => contains(view, after), "initial fields restored");
  await editValue(view, "0.5", "0.625", "Enter");
  const edited = initial.replace("sin(0.5)", "sin(0.625)");
  await waitFor(() => wave.getText() === edited, "inline argument edit affects just the selected input");
  await waitFor(() => contains(view, "sin(0.625)"), "sine input refresh");
  await clickNode(view, "sin(0.625)", "function_call");
  if (process.env.TUA_TEST_PORTS_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_PORTS_SCREENSHOT);
  async function fit() {
    await view.evaluate("document.getElementById('fit').click()");
    await waitFor(() => view.evaluate(`["[data-uniform=time]", "[data-builtin=Sine]", "[data-builtin=Mix]"].every(selector => {
      const r = document.querySelector(selector)?.getBoundingClientRect();
      const bounds = document.getElementById("graph").getBoundingClientRect();
      return r && r.left >= bounds.left && r.right <= bounds.right && r.top >= bounds.top && r.bottom <= bounds.bottom;
    })`), "named ports visible before drag");
  }
  await fit();
  await drag(true, false, "sin(0.625)", "0.3");
  await waitFor(() => wave.getText().includes("const float tuaValue1 = sin(0.625);")
    && wave.getText().includes("mix(tuaValue1, cos(time), tuaValue1)"), "share a built-in result once");
  await waitFor(() => contains(view, "mix(tuaValue1, cos(time), tuaValue1)"), "shared result snapshot before undo");
  if (process.env.TUA_TEST_RESULT_OUTPUT) await fs.writeFile(process.env.TUA_TEST_RESULT_OUTPUT, wave.getText());
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => wave.getText() === edited && contains(view, "sin(0.625)"), "undo result wire");
  await waitFor(() => contains(view, "mix(sin(0.625), cos(time), 0.3)"), "restored two different inputs");
  await fit();
  await drag(true, false, "extern number time;", "0.625");
  await waitFor(() => wave.getText() === edited.replace("sin(0.625)", "sin(time)"), "wire uniform to named angle socket");
  await waitFor(() => view.evaluate("document.querySelectorAll('.react-flow__edge.uniform').length === 2"), "one extern supplies both calls");
  assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
  if (process.env.TUA_TEST_PORTS_OUTPUT) await fs.writeFile(process.env.TUA_TEST_PORTS_OUTPUT, wave.getText());
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  for (const expected of [edited, initial, original.toString()]) {
    await vscode.commands.executeCommand("undo");
    await waitFor(() => wave.getText() === expected, "undo port edit");
  }
  await waitFor(() => contains(view, before), "original shader restored");
  for (const [term, expected] of [["uv.y-0.5", "uv.y- -0.7"], ["uv.y - 0.5", "uv.y - -0.7"]]) {
    const expression = term + " /* keep */";
    await replace(wave, before, expression);
    await editValue(view, "0.5", "-0.7", "Enter");
    await waitFor(() => wave.getText() === original.toString().replace(before, expected + " /* keep */"), "negative subtraction");
    await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
    for (const value of [expression, before]) {
      await vscode.commands.executeCommand("undo");
      await waitFor(() => wave.getText() === original.toString().replace(before, value), "undo negative subtraction");
    }
    await waitFor(() => contains(view, before), "restore the authored wave");
  }
  console.log("SHADER_GRAPH_PORTS passed named sockets, inline input, uniform fan-out, result wire, Syntax and undo");
}

async function exerciseTypedWires(view, wave, original, drag) {
  const run = code => view.evaluate("(() => {" + code + "})()");
  const click = async selector => {
    await waitFor(() => run("return !!document.querySelector(" + JSON.stringify(selector) + ")"), selector);
    await run("document.querySelector(" + JSON.stringify(selector) + ").click()");
  };
  const choose = async (selector, prefix, suffix = "") => {
    await waitFor(() => run("return !!document.querySelector(" + JSON.stringify(selector) + ")"), selector);
    const result = await run(`
      const handle = document.querySelector(${JSON.stringify(selector)});
      handle.focus();
      handle.dispatchEvent(new KeyboardEvent("keydown", {key: "Enter", bubbles: true}));
      const candidates = [...document.querySelectorAll("#wire-menu[open] section button")];
      const row = candidates.find(item => item.textContent.startsWith(${JSON.stringify(prefix)})
        && item.textContent.endsWith(${JSON.stringify(suffix)}));
      if (!row) return candidates.map(item => item.textContent).slice(0, 18);
      row.click();
      return true;
    `);
    assert.equal(result, true, "Expected " + prefix + ", found " + JSON.stringify(result));
  };
  await click("#show-palette");
  await click("[aria-label='Add Texture Coords at center']");
  await click("#close-palette");
  await choose(".draft[data-label='Texture Coords'] .source", "Add · Split Vec2");
  const split = ".draft[data-label='Split Vec2'] ";
  await choose(split + ".source[data-handleid=x]", "Add · Combine2");
  await waitFor(() => contains(view, "Combine2"), "Combine2 draft");
  await click("#fit");
  await waitFor(() => run(`
    return [".draft .source[data-handleid=y]", ".draft[data-label=Combine2] .target[data-input=y]"].every(selector => {
      const handle = document.querySelector(selector);
      const rect = handle?.getBoundingClientRect();
      return rect && document.elementFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2) === handle;
    });
  `), "both channel sockets are under the pointer after Fit");
  await drag(true, false, "Split Vec2", "y", ".source[data-handleid=y]");
  await waitFor(() => run("return document.querySelectorAll('.draft .unlink').length === 3"), "three draft wires");
  assert.equal(wave.getText(), original.toString());
  const y = ".draft[data-label=Combine2] .target[data-input=y]";
  assert.equal(await run("return getComputedStyle(document.querySelector(" + JSON.stringify(y) + ")).pointerEvents"), "all");
  await click(y);
  await click("#wire-menu section button:first-child");
  await waitFor(() => run("return document.querySelectorAll('.draft .unlink').length === 2"), "restore typed default");
  await choose(split + ".source[data-handleid=y]", "Connect · Combine2", " · Y");
  await waitFor(() => run("return document.querySelectorAll('.draft .unlink').length === 3"), "wire the default again");
  await choose(".draft[data-label=Combine2] .source", "Connect · Texel", " · UV");
  const expected = original.toString().replace("    return Texel(texture, uv)",
    "    vec2 tuaWire1 = texture_coords;\r\n    return Texel(texture, vec2(tuaWire1.x, tuaWire1.y))");
  await waitFor(() => wave.getText() === expected, "UV split and combine write an exact shared local")
    .catch(async error => {
      console.log("SHADER_M2_FAILURE", wave.getText(), await run("return document.querySelector('#status').innerText"));
      throw error;
    });
  // Several vectors now expose Y. Wait for the saved split, then use
  // its output specifically. The earlier uv was mutated in this shader.
  const savedSplit = await waitFor(() => run(`
    const cards = [...document.querySelectorAll(".node:not(.draft)")];
    return cards.find(n => n.querySelector("strong")?.textContent === "Split Vec2"
      && n.querySelector(".source.connectable[data-handleid=y]"))?.dataset.node;
  `), "reopened Split Vec2 Y socket");
  await click("#fit");
  if (process.env.TUA_TEST_M2_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_M2_SCREENSHOT);
  await choose('.node[data-node="' + savedSplit + '"] .source[data-handleid=y]', "Connect · Vector 2", " · X");
  await waitFor(() => wave.getText() === expected.replace("tuaWire1.x", "tuaWire1.y"), "reconnect only X");
  const undo = async text => {
    // The undo command acts on the focused editor, not the graph webview.
    await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
    await waitFor(() => vscode.window.activeTextEditor?.document === wave, "focus the shader editor before undo");
    await vscode.commands.executeCommand("workbench.action.focusActiveEditorGroup");
    await vscode.commands.executeCommand("undo");
    await waitFor(() => wave.getText() === text, "one undo per typed edit");
  };
  await undo(expected);
  await undo(original.toString());
  await waitFor(() => contains(view, "Texel(texture, uv)"), "original UV restored");
  await click("#show-palette");
  await click("[aria-label='Add Float Constant at center']");
  await click("#close-palette");
  const preview = async () => {
    await choose(".draft .source", "Scale · Texel", "UV…");
    await waitFor(() => run("return document.querySelector('#wire-menu[open] pre:last-of-type')?.textContent === '((uv) * 0.0)'"), "bridge preview");
  };
  await preview();
  await click("#wire-menu > button:first-of-type");
  assert.equal(wave.getText(), original.toString());
  await preview();
  await click("#wire-menu > button:last-of-type");
  await waitFor(() => wave.getText().includes("Texel(texture, ((uv) * 0.0))"), "confirmed scale bridge");
  await undo(original.toString());
  await waitFor(() => contains(view, "Texel(texture, uv)"), "bridge undone");
  const vertex = "vec4 position(mat4 transform, vec4 pos) { return transform * pos; }";
  await replace(wave, original.toString(), vertex);
  await waitFor(() => contains(view, "transform * pos"), "vertex stage");
  await click("#show-palette");
  await click("[aria-label='Add Mat × Vec at center']");
  await click("#close-palette");
  await choose(".draft .source", "Connect · Vertex Output", " · Pos");
  await waitFor(() => wave.getText() === vertex.replace("transform * pos", "(transform * pos)"),
    "matrix operation binds actual parameter names");
  await undo(vertex);
  await undo(original.toString());
  await waitFor(() => contains(view, "Texel(texture, uv)"), "wave restored after vertex edit");
  assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
  if (await run("return !document.querySelector('#inspector').hidden")) await click("#details");
  console.log("SHADER_GRAPH_M2 passed keyboard sockets, UV split, combine, scoped sharing, reconnect, bridge cancel/apply and undo");
  await exerciseFragments({ view, wave, original, run, click, choose, undo });
}

async function exerciseFragments({ view, wave, original, run, click, choose, undo }) {
  const source = original.toString();
  const helper = "float helper(float phase) { return cos(sin(phase)); }\r\n";
  const base = source.replace("vec4 effect", helper + "vec4 effect");
  await replace(wave, source, base);
  await waitFor(() => contains(view, "cos(sin(phase))"), "helper scope");
  const scope = index => run(`
    const scope = document.getElementById("scope");
    scope.selectedIndex = ${index};
    scope.dispatchEvent(new Event("change", { bubbles: true }));
  `);
  const key = key => run(`
    const graph = document.getElementById("graph");
    graph.focus();
    graph.dispatchEvent(new KeyboardEvent("keydown", { key: ${JSON.stringify(key)}, ctrlKey: true, bubbles: true }));
  `);
  const count = n => waitFor(() => run("return document.querySelectorAll('.draft').length === " + n), n + " draft nodes")
    .catch(async error => {
      console.log("SHADER_M3_FAILURE", await run("return document.querySelector('#status').innerText"));
      throw error;
    });
  await scope(1);
  await clickNode(view, "cos(sin(phase))", "function_call");
  await run(`document.querySelector('.node[data-label="sin(phase)"]').dispatchEvent(
    new MouseEvent("click", { bubbles: true, shiftKey: true }));`);
  const previous = await vscode.env.clipboard.readText();
  try {
    await key("c");
    await waitFor(async () => (await vscode.env.clipboard.readText()).startsWith('{"format":"tua.shader-graph"'), "clipboard fragment");
    await scope(2);
    await waitFor(() => contains(view, "0.01"), "paste destination");
    await key("v");
    await count(2);
    assert(await run(`return document.querySelector(".draft[data-label=Sine] .unlink").textContent.includes("Repair phase")
      && !!document.querySelector(".draft[data-label=Cosine] .unlink")`));
    assert(await run(`return !!document.querySelector(".draft.needs-input[data-label=Sine]")
      && !document.querySelector(".draft.diagnostic, .draft.needs-input[data-label=Cosine]")`));
    await key("d");
    await count(4);
    assert.equal(await run('return document.querySelectorAll(".draft[aria-pressed=true]").length'), 2);
    await key("Delete");
    await count(2);
  } finally {
    if ((await vscode.env.clipboard.readText()).startsWith('{"format":"tua.shader-graph"')) {
      await vscode.env.clipboard.writeText(previous);
    }
  }
  assert.equal(wave.getText(), base);
  await run(`
    const input = document.querySelector(".draft[data-label=Cosine] .target");
    const edge = document.querySelector('.react-flow__edge[data-id="' + input.dataset.handleid + '"]');
    edge.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  `);
  await key("Delete");
  await waitFor(() => run("return !document.querySelector('.draft[data-label=Cosine] .unlink')"), "remove draft edge");
  await choose(".draft[data-label=Sine] .source", "Connect · Cosine", " · Angle");
  await waitFor(() => run("return !!document.querySelector('.draft[data-label=Cosine] .unlink')"), "restore draft edge");
  await choose(".draft[data-label=Sine] .target", "Connect · time");
  await waitFor(() => run(`return !document.querySelector(".draft[data-label=Sine] .unlink").textContent.includes("Repair")`), "repair phase");
  assert(!await run("return !!document.querySelector('.draft.needs-input')"), "repair clears the draft warning");
  if (process.env.TUA_TEST_M3_SCREENSHOT) {
    await click(".draft[data-label=Cosine]");
    await click("#zoom-reset");
    await waitFor(() => run("return document.getElementById('zoom-reset').textContent === '100%'"), "draft evidence zoom");
    await click(".draft[data-label=Sine]");
    await run(`document.querySelector(".draft[data-label=Cosine]").dispatchEvent(
      new MouseEvent("click", { bubbles: true, shiftKey: true }));`);
    await view.evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))");
    await captureEvidence(wave, process.env.TUA_TEST_M3_SCREENSHOT);
  }
  await choose(".draft[data-label=Cosine] .source", "Connect · Multiply", " · B");
  const connected = base.replace("0.01;", "cos(sin(time));");
  await waitFor(() => wave.getText() === connected, "copied chain connected in the other scope");
  await waitFor(() => contains(view, "cos(sin(time))"), "copied chain visible");
  if (process.env.TUA_TEST_M3_OUTPUT) await fs.writeFile(process.env.TUA_TEST_M3_OUTPUT, wave.getText());
  const preview = () => waitFor(() => run("return !!document.querySelector('#wire-menu[open] > ul')"), "removal preview")
    .catch(async error => {
      console.log("SHADER_M3_REMOVE", await run("return document.querySelector('#status').innerText"));
      throw error;
    });
  await clickNode(view, "cos(sin(time))", "function_call");
  await run(`
    const node = document.querySelector('.node[data-label="cos(sin(time))"]');
    const edge = document.querySelector('.react-flow__edge[data-id="' + node.dataset.node + '"]');
    edge.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  `);
  await key("Delete");
  await preview();
  assert.equal(await run('return document.querySelector("#wire-heading").textContent'), "Disconnect selection?");
  await click("#wire-menu > button:first-of-type");
  assert.equal(wave.getText(), connected);
  await clickNode(view, "cos(sin(time))", "function_call");
  const clipboard = await vscode.env.clipboard.readText();
  await key("x");
  await preview();
  assert.equal(await run('return document.querySelector("#wire-menu pre").textContent'), "cos(sin(time))");
  assert.equal(await run('return document.querySelector("#wire-menu pre:last-of-type").textContent'), "0.0");
  await click("#wire-menu > button:first-of-type");
  assert.equal(wave.getText(), connected);
  assert.equal(await vscode.env.clipboard.readText(), clipboard);
  await key("Delete");
  await preview();
  await click("#wire-menu > button:last-of-type");
  const removed = base.replace("0.01;", "0.0;");
  await waitFor(() => wave.getText() === removed && contains(view, "0.0"), "delete only the copy");
  await undo(connected);
  await waitFor(() => contains(view, "cos(sin(time))"), "undo restores the copy");
  await clickNode(view, "cos(sin(time))", "function_call");
  await run(`document.querySelector('.node[data-label="sin(time)"]').dispatchEvent(
    new MouseEvent("click", { bubbles: true, shiftKey: true }));`);
  try {
    await key("x");
    await preview();
    await click("#wire-menu > button:last-of-type");
    await waitFor(() => wave.getText() === removed && contains(view, "0.0"), "confirmed group cut");
    assert.equal(JSON.parse(await vscode.env.clipboard.readText()).cards.length, 2);
    await undo(connected);
    await waitFor(() => contains(view, "cos(sin(time))"), "undo restores cut selection");
  } finally {
    if ((await vscode.env.clipboard.readText()).startsWith('{"format":"tua.shader-graph"')) {
      await vscode.env.clipboard.writeText(clipboard);
    }
  }
  console.log("SHADER_GRAPH_W13 passed group discard, cancel, safe delete, atomic Cut and undo");
  await undo(base);
  await waitFor(() => contains(view, "0.01"), "undo reaches the active function");
  await scope(0);
  await waitFor(() => contains(view, "cos(sin(phase))"), "return to all functions before undo");
  await undo(source);
  await waitFor(async () => await contains(view, "0.01") && run("return document.querySelector('#scope').options.length === 2"), "original wave restored");
  if (await run("return !document.querySelector('#inspector').hidden")) await click("#details");
  console.log("SHADER_GRAPH_W11 passed cross-scope copy, paste, duplicate, missing binding repair, connect and undo");
}

async function exerciseCanvasCards(view, wave, original, drag) {
  const run = script => view.evaluate("(() => {" + script + "})()");
  const click = selector => run("document.querySelector(" + JSON.stringify(selector) + ").click()");
  const undo = async text => {
    // The undo command acts on the focused editor, not the graph webview.
    await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
    await waitFor(() => vscode.window.activeTextEditor?.document === wave, "focus the shader editor before undo");
    await vscode.commands.executeCommand("workbench.action.focusActiveEditorGroup");
    await vscode.commands.executeCommand("undo");
    await waitFor(() => wave.getText() === text, "undo canvas operation");
  };
  await click("#clear-shader");
  await click("#clear-confirm [value=cancel]");
  assert.equal(wave.getText(), original.toString());
  await click("#clear-shader");
  await click("#clear-confirm [value=clear]");
  await waitFor(() => view.evaluate("!!document.querySelector('.starter:not([hidden])') && !!document.querySelector('.react-flow__pane')"), "empty canvas starter");
  await run(`
    document.querySelector(".react-flow__pane").dispatchEvent(new MouseEvent("contextmenu", {
      bubbles: true, cancelable: true, clientX: 130, clientY: 180
    }));
    document.querySelector("[data-item=cos]").click();
  `);
  await waitFor(() => contains(view, "Cosine"), "place Cosine on an empty shader");
  assert.equal(wave.getText(), "");
  await click(".draft button");
  await waitFor(async () => !await contains(view, "Cosine"), "discard without source edit");
  await undo(original.toString());
  await waitFor(() => contains(view, "0.01"), "restore wave after clearing");
  await click("#details");
  await click("#show-palette");
  await click("#collapse-all");
  assert.equal(await view.evaluate("document.querySelectorAll('#palette-items details[open]').length"), 0);
  await click("#expand-all");
  assert(await view.evaluate("document.querySelectorAll('#palette-items details[open]').length > 4"));
  await click("[aria-label='Add Code Preview at center']");
  await waitFor(() => view.evaluate("!!document.querySelector('.code-card')"), "palette places a following preview");
  await clickNode(view, "0.01");
  await waitFor(() => view.evaluate("document.querySelector('.code-card pre')?.textContent === '0.01'"), "preview follows literal");
  await click(".code-card [aria-label='Collapse preview']");
  await waitFor(() => view.evaluate("!document.querySelector('.code-card pre')"), "collapse preview");
  await click(".code-card [aria-label='Remove preview']");
  await waitFor(() => view.evaluate("!document.querySelector('.code-card')"), "remove preview before fitting");
  await click("#fit");
  const drop = canceled => run(`${palettePointer}
    return paletteDrag(document.querySelector('[data-item=sin]'), blankCanvas(0.6, 0.35), { cancel: ${canceled} });
  `);
  await drop(true);
  assert.equal(await contains(view, "Sine"), false);
  await click("#show-palette");
  await view.evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))");
  const [x, y] = await drop(false);
  await waitFor(() => contains(view, "Sine"), "draft Sine after blank drop");
  const rect = await run("const r = document.querySelector('.draft').getBoundingClientRect(); return [r.x, r.y]");
  assert(Math.abs(rect[0] - x) < 3 && Math.abs(rect[1] - y) < 3, JSON.stringify({ rect, x, y }));
  await click("#close-palette");
  await run(`
    const field = document.querySelector('#inspector [aria-label="Draft Angle"]');
    field.focus();
    field.value = "0.25";
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  `);
  await waitFor(() => view.evaluate("document.querySelector('.draft input')?.value === '0.25'"), "Inspector edits the draft angle");
  if (process.env.TUA_TEST_DRAFT_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_DRAFT_SCREENSHOT);
  await click('#inspector [aria-label^="Connections for Angle"]');
  assert(await run(`return !!document.querySelector("#wire-menu[open] section button")`));
  await run(`document.querySelector("#wire-menu").close()`);
  await editValue(view, "0.25", "0.5", "Enter");
  await waitFor(() => view.evaluate("document.querySelector('.draft input')?.defaultValue === '0.5'"), "draft angle updated");
  assert.equal(wave.getText(), original.toString());
  assert.equal(wave.isDirty, false);
  await click("#details");
  await click("#fit");
  await drag(true, true, "Sine", "0.01");
  await replace(wave, "0.01", "0.04");
  await waitFor(() => contains(view, "0.04"), "user change arrives during draft wire");
  await view.evaluate("document.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, view: window }))");
  assert.equal(wave.getText(), original.toString().replace("0.01", "0.04"));
  await undo(original.toString());
  await waitFor(() => contains(view, "0.01"), "stale wire keeps the draft for a fresh connection");
  assert.equal(await view.evaluate("document.querySelector('.draft input')?.value"), "0.5");
  await click("#fit");
  await drag(true, false, "Sine", "0.01");
  const connected = original.toString().replace("0.01", "sin(0.5)");
  await waitFor(() => wave.getText() === connected, "first draft wire makes one exact edit");
  if (process.env.TUA_TEST_M1_OUTPUT) await fs.writeFile(process.env.TUA_TEST_M1_OUTPUT, wave.getText());
  await waitFor(() => contains(view, "sin(0.5)"), "connected sine");
  await click("#zoom-reset");
  await waitFor(() => view.evaluate("document.getElementById('zoom-reset').textContent === '100%'"), "inspect at readable zoom");
  await clickNode(view, "sin(0.5)", "function_call");
  await click('.node[data-label="sin(0.5)"] .preview-code');
  const snippet = value => view.evaluate("document.querySelector('.code-card pre')?.textContent === " + JSON.stringify(value));
  await waitFor(() => snippet("sin(0.5)"), "preview pinned to sine");
  await clickNode(view, "sin(uv.y * 20.0 + time) * sin(0.5)", "binary_expression");
  assert(await snippet("sin(0.5)"));
  await replace(wave, "0.5", "0.625");
  await waitFor(() => snippet("sin(0.625)"), "pinned preview tracks unsaved edit");
  await click(".code-card .code-ports button");
  await waitFor(() => view.evaluate("!document.querySelector('#restore-view').hidden"), "frame the pin after a text change");
  assert(await snippet("sin(0.625)"), "framing keeps the unsaved source pin");
  assert(await view.evaluate("document.querySelector('.node[aria-pressed=true]').dataset.label.endsWith('* sin(0.625)')"),
    "framing the pin does not select the producer");
  await click("#restore-view");
  await click(".code-card .controls button:nth-child(2)");
  await waitFor(() => {
    const editor = vscode.window.activeTextEditor;
    return editor?.document === wave && wave.getText(editor.selection) === "sin(0.625)";
  }, "preview reveals the exact GLSL source");
  if (process.env.TUA_TEST_M1_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_M1_SCREENSHOT);
  await click(".code-header button");
  await waitFor(() => snippet("sin(uv.y * 20.0 + time) * sin(0.625)"), "unpin follows Multiply");
  await click(".code-card [aria-label='Remove preview']");
  await undo(connected);
  await undo(original.toString());
  await waitFor(() => contains(view, "0.01"), "draft wire undone");
  await vscode.commands.executeCommand("redo");
  await waitFor(() => contains(view, "sin(0.5)"), "connected draft redo");
  await undo(original.toString());
  await waitFor(() => contains(view, "0.01"), "draft workflow restored");
  assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
  console.log("SHADER_GRAPH_M1 passed empty canvas, clear, canceled drag, placement, exact wire, Code Preview, undo and redo");
}

async function exerciseSelection(view, wave, original, layout, drag) {
  const run = script => view.evaluate("(() => {" + script + "})()");
  await run(`
    document.getElementById("mode-select").click();
    const pane = document.querySelector(".react-flow__pane");
    const r = document.querySelector('.node[data-label="0.01"]').getBoundingClientRect();
    const fire = (target, type, x, y) => target.dispatchEvent(new MouseEvent(type,
      { view: window, bubbles: true, cancelable: true, clientX: x, clientY: y }));
    fire(pane, "mousedown", r.x - 1, r.y - 1);
    fire(document, "mousemove", r.right + 1, r.bottom + 1);
    fire(document, "mouseup", r.right + 1, r.bottom + 1);
    document.querySelector('.node[data-label="20.0"]').dispatchEvent(new MouseEvent("click", { bubbles: true, shiftKey: true }));
  `);
  await waitFor(() => run('return document.querySelectorAll(".node[aria-pressed=true]").length === 2'), "box and Shift selection");
  const positions = async () => Object.values(JSON.parse(await fs.readFile(layout, "utf8")).positions);
  const [before] = await positions();
  await drag(false);
  await waitFor(async () => {
    const [a, b] = await positions();
    return b && b.x > 0 && a.x === before.x + b.x && a.y === before.y + b.y;
  }, "dragged group shares one layout delta");
  const moved = await positions();
  await run(`
    const graph = document.querySelector("#graph");
    graph.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", altKey: true, bubbles: true }));
  `);
  await waitFor(async () => (await positions()).every((p, i) => p.x === moved[i].x + 24), "keyboard group move");
  assert(await run(`
    const key = (type, target) => target.dispatchEvent(new KeyboardEvent(type, { key: " ", bubbles: true }));
    const pan = () => document.getElementById("mode-pan").getAttribute("aria-pressed") === "true";
    key("keydown", document.querySelector(".node input"));
    if (pan()) return false;
    key("keydown", document.getElementById("graph"));
    if (!pan()) return false;
    key("keyup", document.getElementById("graph"));
    if (pan()) return false;
    document.getElementById("mode-pan").click();
    return pan();
  `));
  await clickNode(view, "0.01");
  assert.equal(wave.getText(), original.toString());
  assert.equal(wave.isDirty, false);
  console.log("SHADER_GRAPH_W10 passed box, modifier, group drag, keyboard move, Space and input focus");
}

async function exerciseFlow(view, wave, original, layout) {
  // Drive the canvas inside its iframe so mouse coordinates match the webview.
  await view.evaluate("document.getElementById('fit').click()");
  await waitFor(() => view.evaluate(`["20.0", "0.01"].every(text => {
    const node = Array.from(document.querySelectorAll(".node")).find(item => item.dataset.label === text);
    const rect = node.getBoundingClientRect();
    const bounds = document.getElementById("graph").getBoundingClientRect();
    return rect.left > bounds.left && rect.right < bounds.right && rect.top > bounds.top && rect.bottom < bounds.bottom;
  })`), "Fit brings both literals into view");
  async function drag(connect, hold = false, from = "20.0", to = "0.01", output = ".source") {
    await view.evaluate(`new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))`);
    await view.evaluate(`(() => {
      function part(label, selector) {
        const code = Array.from(document.querySelectorAll(".node")).find(item => item.dataset.label === label);
        return code.closest(".react-flow__node").querySelector(selector);
      }
      function center(element) {
        const rect = element.getBoundingClientRect();
        return [rect.x + rect.width / 2, rect.y + rect.height / 2];
      }
      function mouse(element, type, [clientX, clientY]) {
        element.dispatchEvent(new MouseEvent(type, {
          view: window, bubbles: true, cancelable: true, clientX, clientY,
          button: 0, buttons: type === "mouseup" ? 0 : 1,
        }));
      }
      const connect = ${connect};
      const start = connect ? part(${JSON.stringify(from)}, ${JSON.stringify(output)}) : part("0.01", ".node");
      const [x, y] = center(start);
      const end = connect ? center(Array.from(document.querySelectorAll(".target")).find(port => port.dataset.input === ${JSON.stringify(to)})) : [x + 12, y + 8];
      mouse(start, "mousedown", [x, y]);
      mouse(document, "mousemove", [x + 6, y + 4]);
      mouse(document, "mousemove", end);
      if (!${hold}) mouse(document, "mouseup", end);
    })()`);
  }
  await drag(false);
  await waitFor(async () => {
    const data = await fs.readFile(layout, "utf8").catch(() => undefined);
    return data && Object.values(JSON.parse(data).positions).some(point => point.x > 0 && point.y > 0);
  }, "drag stores a position in the layout file");
  assert.equal(wave.isDirty, false);
  assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
  await exerciseSelection(view, wave, original, layout, drag);
  await drag(true);
  const shared = original.toString().replace("    uv.x +=", "    const float tuaValue1 = 20.0;\r\n    uv.x +=")
    .replace("uv.y * 20.0", "uv.y * tuaValue1").replace("* 0.01", "* tuaValue1");
  await waitFor(() => wave.getText() === shared, "wire creates a shared GLSL value");
  await waitFor(() => view.evaluate("document.querySelectorAll('.react-flow__edge.shared').length === 2"),
    "a single output feeds both operands");
  await editValue(view, "20.0", "0.025", "blur");
  await waitFor(() => wave.getText() === shared.replace("20.0", "0.025"), "editing a shared value updates the declaration")
    .catch(async error => {
      console.log("WIRE_EDIT", wave.getText(), await view.evaluate("document.getElementById('status').textContent"));
      throw error;
    });
  if (process.env.TUA_TEST_WIRE_OUTPUT) await fs.writeFile(process.env.TUA_TEST_WIRE_OUTPUT, wave.getText());
  await waitFor(() => contains(view, "0.025"), "shared output refresh");
  await view.evaluate("Array.from(document.querySelectorAll('.unlink')).find(button => button.closest('.node').dataset.label.startsWith('sin(')).click()");
  await waitFor(() => view.evaluate("!!document.querySelector('#wire-menu[open] > ul')"), "preview retained constant");
  assert.equal(wave.getText(), shared.replace("20.0", "0.025"));
  await view.evaluate("document.querySelector('#wire-menu > button:last-of-type').click()");
  await waitFor(() => wave.getText().includes("* 0.025;"), "disconnect retains current value");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => wave.getText() === shared.replace("20.0", "0.025"), "undo disconnect");
  await vscode.commands.executeCommand("undo");
  await waitFor(() => wave.getText() === shared, "undo inline shared edit");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => !wave.isDirty && wave.getText() === original.toString(), "undo numeric handle drag");
  await waitFor(() => contains(view, "0.01"), "restored graph after dragging a wire");
  await drag(true, true);
  await replace(wave, "0.01", "0.04");
  await waitFor(() => contains(view, "0.04"), "new source reaches a graph during a connection");
  await view.evaluate("document.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, view: window }))");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  assert.equal(wave.getText(), original.toString().replace("0.01", "0.04"));
  await vscode.commands.executeCommand("undo");
  await waitFor(() => !wave.isDirty && wave.getText() === original.toString(), "stale wire leaves the newer edit undoable");
  await waitFor(() => contains(view, "0.01"), "undo after a stale connection");
  await view.evaluate("document.getElementById('zoom-reset').click()");
  await exercisePorts(view, wave, original, drag);
  await exerciseCanvasCards(view, wave, original, drag);
  await exerciseTypedWires(view, wave, original, drag);
}

async function exercisePalette(view, wave, original) {
  const run = script => view.evaluate("(() => {" + script + "})()");
  const search = query => run(`
    const field = document.getElementById("search-nodes");
    field.value = ${JSON.stringify(query)};
    field.dispatchEvent(new Event("input", { bubbles: true }));
  `);
  const all = () => run(`
    const scope = document.getElementById("scope");
    scope.value = "";
    scope.dispatchEvent(new Event("change", { bubbles: true }));
  `);
  await clickNode(view, "0.01");
  await run('document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "A", shiftKey: true, bubbles: true }))');
  const filter = name => run(`document.querySelector('[data-filter="${name}"]').click()`);
  await filter("effects");
  await search("posterize");
  assert.deepEqual(await run("return [...document.querySelectorAll('[data-item]')].map(row => row.dataset.item)"),
    ["sample:posterize"]);
  await filter("nodes");
  assert.deepEqual(await run("return [...document.querySelectorAll('[data-item]')].map(row => row.dataset.item)"),
    ["posterizeColor"], "the Color node is independent of the Posterize preset");
  await search("no-such-operation");
  assert(await run("return !!document.querySelector('.palette-empty')"));
  await run("document.querySelector('.palette-empty button').click()");
  assert(await run(`return document.activeElement.id === "search-nodes" && !document.querySelector('[data-item^="sample:"]')`));
  await filter("all");
  assert(await run(`return !!document.querySelector("[data-item=sin]") && !!document.querySelector('[data-item^="sample:"]')`));
  assert(await run("const list = document.querySelector('#palette-items'); return list.scrollWidth <= list.clientWidth"));
  await search("multiply");
  assert.deepEqual(await view.evaluate("[...document.querySelectorAll('#palette-items [data-item]')].map(row => row.dataset.item)"),
    ["multiply", "multiplyVec2", "multiplyVec3", "multiplyVec4", "multiplyColor", "maskCombine", "blendModes", "complexMultiply", "quaternionMultiply"]);
  await run('document.getElementById("search-nodes").dispatchEvent(new KeyboardEvent("keydown", {key:"Enter", bubbles:true}))');
  const multiplied = original.toString().replace("0.01", "(0.01 * 1.0)");
  await waitFor(() => wave.getText() === multiplied, "palette wraps the selected literal once");
  await waitFor(() => view.evaluate("!!document.querySelector('[data-item=extract]')"), "palette returns to all categories after inserting");
  await clickNode(view, "0.01 * 1.0", "binary_expression");
  await run('document.querySelector("[data-item=extract]").click()');
  await waitFor(() => view.evaluate("document.getElementById('extract').open"), "create helper dialog");
  await replace(wave, "20.0", "22.0");
  await waitFor(() => view.evaluate("!document.getElementById('extract').open"), "stale creation closes");
  assert(!wave.getText().includes("tuaGraph"));
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => contains(view, "20.0"), "restored input before creation");
  await clickNode(view, "0.01 * 1.0", "binary_expression");
  await run(`
    document.querySelector("[data-item=extract]").click();
    document.querySelector("#extract input").value = "tuaGain";
    document.querySelector("#extract button[value=create]").click();
  `);
  await waitFor(() => wave.getText().includes("float tuaGain(float value)") && wave.getText().includes("tuaGain(0.01)"), "helper and call applied together");
  await waitFor(() => view.evaluate("document.getElementById('scope').selectedOptions[0].text.startsWith('tuaGain')"
    + " && !document.querySelector('.node[data-label=\"20.0\"]')"), "focused function view");
  await editValue(view, "1.0", "0.75", "Enter");
  await waitFor(() => wave.getText().includes("return value * 0.75;"), "edit inside subgraph");
  await waitFor(() => contains(view, "0.75"), "subgraph stays open after edit");
  if (process.env.TUA_TEST_PALETTE_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_PALETTE_SCREENSHOT);
  await all();
  await waitFor(() => contains(view, "20.0"), "return to main graph");
  // A pointer can only drop on a card that is on screen.
  await run('document.getElementById("fit").click()');
  await view.evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))");
  await run(`${palettePointer}
    paletteDrag(document.querySelector('[data-item="call:tuaGain"]'), document.querySelector('.node[data-label="20.0"]'));
  `);
  await waitFor(() => wave.getText().includes("tuaGain(20.0)"), "drag helper onto a second input");
  await waitFor(() => view.evaluate("document.querySelectorAll('.node .drill').length === 2"), "both instances link to the definition");
  await run('document.querySelector(".node .drill").click()');
  await waitFor(() => view.evaluate("!document.querySelector('.node .drill')"), "open subgraph from call");
  assert(await contains(view, "0.75"));
  assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
  if (process.env.TUA_TEST_PALETTE_OUTPUT) await fs.writeFile(process.env.TUA_TEST_PALETTE_OUTPUT, wave.getText());
  await all();
  await run('document.getElementById("close-palette").click()');
  // The picker returns focus to its toggle. Drive each undo from the text
  // split and let both views consume it before dispatching another command.
  for (const [removed, restored] of [
    ["tuaGain(20.0)", "20.0"],
    ["0.75", "1.0"],
    ["tuaGain", "0.01 * 1.0"],
    ["(0.01 * 1.0)", "0.01"],
  ]) {
    await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
    assert(wave.getText().includes(removed), "expected an individual undo step for " + removed);
    await vscode.commands.executeCommand("undo");
    await waitFor(() => !wave.getText().includes(removed) && contains(view, restored), "undo " + removed);
  }
  assert.equal(wave.getText(), original.toString());
  await waitFor(() => view.evaluate("!document.querySelector('.node .drill') && document.getElementById('scope').options.length === 2"), "undo restores original function list");
  console.log("SHADER_GRAPH_PALETTE passed search, insertion, stale dialog, extraction, scoped edit, drag reuse, call navigation and undo");
}

async function exercisePresets(view, wave, original) {
  const open = () => waitFor(() => view.evaluate(`(() => {
    const button = document.getElementById("show-presets");
    if (button.disabled) return false;
    button.click();
    if (!document.getElementById("presets").open) return false;
    const search = document.getElementById("preset-search");
    search.value = "wave";
    search.dispatchEvent(new Event("input"));
    return [...document.getElementById("preset-results").options].map(option => option.text);
  })()`), "preset picker on a current document");
  assert.deepEqual(await open(), ["Wave", "Vertex Wave"]);
  const expected = (await view.evaluate("document.getElementById('preset-source').textContent")).replaceAll("\n", "\r\n");
  assert(expected.includes("tuaPresetWave(image, coords, time, 0.025, 28.0, 1.6)"));
  assert(expected.includes("tuaWaveDistort(uv, clockTime, strength, frequency, speed)"));
  assert.equal(wave.getText(), original.toString());
  await replace(wave, "20.0", "21.0");
  await waitFor(() => view.evaluate("!document.getElementById('presets').open"), "new text invalidates preset preview");
  await waitFor(() => contains(view, "21.0"), "new shader snapshot visible after dismissing the stale preview");
  await open();
  await view.evaluate("document.getElementById('preset-apply').click()");
  assert.equal(await view.evaluate("document.getElementById('preset-apply').textContent"), "Confirm replacement");
  assert.equal(wave.getText(), original.toString().replace("20.0", "21.0"));
  await view.evaluate("document.getElementById('preset-cancel').click()");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => contains(view, "20.0"), "shader restored after stale preset");
  await open();
  if (process.env.TUA_TEST_PICKER_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_PICKER_SCREENSHOT);
  await view.evaluate("document.getElementById('preset-apply').click()");
  await waitFor(() => wave.getText() === expected, "single CRLF template edit").catch(async error => {
    console.log("Preset edit status", await view.evaluate("document.getElementById('status').textContent"), wave.getText());
    throw error;
  });
  await waitFor(() => view.evaluate(`document.getElementById("scope").selectedOptions[0].text.startsWith("effect")
    && document.querySelectorAll(".node[data-family=UV] .scalar").length === 3
    && document.querySelector(".node[data-family=UV] .out").textContent === "vec4"`), "focused wave card with typed output");
  await editValue(view, "0.025", "0.035", "Enter");
  const changed = expected.replace("0.025", "0.035");
  await waitFor(() => wave.getText() === changed, "preset strength edit");
  await waitFor(() => view.evaluate(`document.querySelector('[aria-label="Wave · strength"]')?.value === "0.035"`), "updated preset card");
  assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
  if (process.env.TUA_TEST_PRESET_OUTPUT) await fs.writeFile(process.env.TUA_TEST_PRESET_OUTPUT, changed);
  if (process.env.TUA_TEST_PRESET_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_PRESET_SCREENSHOT);
  await view.evaluate("document.querySelector('.node[data-family=UV] .drill').click()");
  await waitFor(() => view.evaluate(`document.querySelector("#scope").selectedOptions[0].text.startsWith("tuaPresetWave")
    && !!document.querySelector('.node[data-label^="tuaWaveDistort("]')`), "drill into wave implementation");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  for (const source of [expected, original.toString()]) {
    await vscode.commands.executeCommand("workbench.action.focusFirstEditorGroup");
    await waitFor(() => vscode.window.activeTextEditor?.document === wave, "focus wave source for preset undo");
    await vscode.commands.executeCommand("undo");
    await waitFor(() => wave.getText() === source, "undo preset action");
  }
  await waitFor(() => contains(view, "0.01"), "restored shader after preset undo");
  await clickNode(view, "Texel(texture, uv)", "function_call");
  await open();
  assert(await view.evaluate("!document.getElementById('preset-sample').hidden"));
  await view.evaluate("document.getElementById('preset-sample').click()");
  const helper = expected.split("vec4 effect")[0].replace("extern number time;", "").trim();
  const wrapped = original.toString().replace("vec4 effect", helper + "\r\n\r\nvec4 effect")
    .replace("Texel(texture, uv)", "tuaPresetWave(texture, uv, time, 0.025, 28.0, 1.6)");
  await waitFor(() => wave.getText() === wrapped, "one sample wrapped in place with existing time uniform");
  await waitFor(() => view.evaluate("!!document.querySelector('.node[data-family=UV] .drill')"), "inserted instance is navigable");
  if (process.env.TUA_TEST_SAMPLE_OUTPUT) await fs.writeFile(process.env.TUA_TEST_SAMPLE_OUTPUT, wave.getText());
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => wave.getText() === original.toString() && contains(view, "Texel(texture, uv)"), "undo sample wrapper");
  await view.evaluate(`document.getElementById("show-palette").click(); document.getElementById("fit").click()`);
  await view.evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))");
  await view.evaluate(`(() => {
    ${palettePointer}
    paletteDrag(document.querySelector('[data-item="sample:posterize"]'), document.querySelector('.node[data-builtin=Texel]'));
  })()`);
  await waitFor(() => wave.getText().includes("tuaPresetPosterize(texture, uv, 4.0)"), "drag preset onto Texel");
  await waitFor(() => view.evaluate(`Array.from(document.querySelectorAll('.node[data-kind=function_call][data-label^="tuaPresetPosterize("] .target'))
    .map(port => port.dataset.glsl).join(",") === "Image,vec2,float"`), "typed texture, UV and float ports");
  await view.evaluate("document.getElementById('close-palette').click()");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => wave.getText() === original.toString() && contains(view, "Texel(texture, uv)"), "undo dropped preset");
  await open();
  await view.evaluate(`(() => {
    const rows = document.getElementById("preset-results");
    rows.selectedIndex = 1;
    rows.dispatchEvent(new Event("change"));
    document.getElementById("preset-stage").click();
  })()`);
  await waitFor(() => view.evaluate("document.getElementById('preset-stage').textContent === 'Insert vertex stage'"),
    "the server previews just the appended vertex stage");
  const extra = await view.evaluate("document.getElementById('preset-source').textContent");
  assert(extra.includes("vec4 position(") && !extra.includes("vec4 effect(") && !extra.includes("extern number time"));
  assert.equal(wave.getText(), original.toString());
  await view.evaluate("document.getElementById('preset-stage').click()");
  await waitFor(() => wave.getText() === original.toString() + extra, "append exactly the reviewed stage");
  // The pixel literals are identical before and after append. Observe the
  // actual function list on both sides of undo before placing another draft.
  await waitFor(() => view.evaluate(`[...document.querySelector("#scope").options]
    .some(option => option.text.startsWith("position "))`), "vertex stage visible in the graph");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  const originalGraph = () => wave.getText() === original.toString()
    && view.evaluate(`document.querySelector("#scope").options.length === 2
      && !!document.querySelector('.node[data-builtin=Texel]') && !document.querySelector('.draft')`);
  await waitFor(originalGraph, "undo stage insertion");
  await open();
  await view.evaluate("document.getElementById('preset-draft').click()");
  await waitFor(() => view.evaluate("document.querySelector('.draft strong')?.textContent === 'Wave'"), "independent Wave draft");
  assert.equal(wave.getText(), original.toString());
  await editValue(view, "0.025", "0.05", "Enter");
  await waitFor(() => view.evaluate("document.querySelector('.draft .scalar')?.value === '0.05'"), "edit a detached Wave");
  await view.evaluate(`(() => {
    const port = document.querySelector(".draft .source");
    port.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    const row = [...document.querySelectorAll("#wire-menu[open] section button")]
      .find(b => b.textContent.startsWith("Connect · Fragment Output"));
    row?.click();
  })()`);
  await waitFor(() => wave.getText().includes("tuaPresetWave(texture, texture_coords, time, 0.05, 28.0, 1.6)")
    && view.evaluate(`!document.querySelector(".draft") && !!document.querySelector('[aria-label="Wave · strength"]')`),
    "connect Wave using actual stage inputs");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(originalGraph, "undo draft insertion");
  await open();
  const noise = await view.evaluate(`(() => {
    const input = document.getElementById("preset-search");
    input.value = "noise texture";
    input.dispatchEvent(new Event("input"));
    const preview = document.getElementById("preset-source").textContent;
    document.getElementById("preset-apply").click();
    return preview;
  })()`);
  const noiseSource = noise.replaceAll("\n", "\r\n");
  assert(noiseSource.includes("extern Image noiseTexture;"));
  await waitFor(() => wave.getText() === noiseSource, "noise template with an independent texture");
  const call = "tuaPresetTextureNoiseWater(image, coords, time, 0.05, 0.05, noiseTexture, 64.0, 65.0)";
  await clickNode(view, call, "function_call");
  await view.evaluate(`(() => {
    if (document.getElementById("inspector").hidden) document.getElementById("details").click();
    document.getElementById("inspect-tab").click();
  })()`);
  const roles = await view.evaluate(`(() => {
    const field = document.querySelector('.preset-field select[aria-label="Noise texture"]');
    if (!field) return [];
    const names = [...field.options].map(o => o.text);
    field.selectedIndex = names.indexOf("image");
    field.dispatchEvent(new Event("change"));
    return names;
  })()`);
  assert.deepEqual(roles.sort(), ["image", "noiseTexture"]);
  const overridden = noiseSource.replace(", noiseTexture,", ", image,");
  await waitFor(() => wave.getText() === overridden, "override only the noise texture");
  await clickNode(view, call.replace("noiseTexture", "image"), "function_call");
  await view.evaluate(`[...document.querySelectorAll("#inspector-body button")].find(b => b.textContent === "Reset instance").click()`);
  await waitFor(() => wave.getText() === noiseSource, "restore the noise binding");
  await view.evaluate("document.getElementById('details').click()");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  for (const text of [overridden, noiseSource, original.toString()]) {
    await vscode.commands.executeCommand("undo");
    await waitFor(() => wave.getText() === text, "undo each preset input edit separately");
  }
  await waitFor(() => contains(view, "0.01"), "graph restored after resetting a preset instance");
  console.log("SHADER_GRAPH_PRESETS passed dirty preview, stale rejection, replace, named controls, drill, Texel wrap, palette drop, stage insertion, draft wiring, texture override, reset and undo");
}

async function exerciseInspector(view, wave, original) {
  const run = code => view.evaluate("(() => {" + code + "})()");
  await run("document.querySelector('#details').click()");
  await waitFor(() => run('return !!document.querySelector("#inspector-body .inspect-number .primary")'),
    "Inspector receives the selected literal from the document");
  assert.deepEqual(await run(`
    const panel = document.querySelector("#inspector-body");
    return [panel.querySelector("h3").textContent, panel.querySelector(".inspect-meta").lastChild.textContent,
      panel.scrollWidth <= panel.clientWidth, panel.querySelector(".primary").disabled];
  `), ["Number", "Line " + (wave.positionAt(wave.getText().indexOf("0.01")).line + 1), true, true]);
  if (process.env.TUA_TEST_INSPECTOR_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_INSPECTOR_SCREENSHOT);
  assert.equal(await run(`return document.querySelector("#inspector .palette-glyph").textContent`), "1.0");
  await run(`document.querySelector("#inspector .inspect-layout summary").click()`);
  assert(await run(`return !document.querySelector("#inspector .inspect-layout").open`));
  await run(`document.querySelector('#inspector [aria-label^="Connections for Output"]').click()`);
  assert(await run(`return !!document.querySelector("#wire-menu[open] section button")`));
  await run(`document.querySelector("#wire-menu").close()`);
  const edit = key => run(`
    const field = document.querySelector("#inspector .inspect-number input");
    field.focus();
    field.value = "0.025";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new KeyboardEvent("keydown", { key: ${JSON.stringify(key)}, bubbles: true }));
    return field.value;
  `);
  assert.equal(await edit("Escape"), "0.01");
  assert.equal(wave.isDirty, false);
  await edit("Enter");
  await waitFor(() => wave.getText() === original.toString().replace("0.01", "0.025"), "inspector applies the literal");
  await waitFor(() => contains(view, "0.025"), "inspector update reaches the canvas");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => wave.getText() === original.toString() && contains(view, "0.01"), "undo inspector edit");
  const expression = "sin(uv.y * 20.0 + time)";
  await clickNode(view, expression, "function_call");
  await waitFor(() => run(`return document.querySelector("#inspector .inspect-source textarea")?.value === ${JSON.stringify(expression)}`),
    "source block follows the selected function");
  assert.equal(await run(`return document.querySelector("#inspector .palette-glyph").textContent`), "sin");
  assert(await run(`return !document.querySelector("#inspector .inspect-layout").open`), "fold state survives selection changes");
  await run(`document.querySelector("#inspector .inspect-layout summary").click()`);
  if (process.env.TUA_TEST_SOURCE_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_SOURCE_SCREENSHOT);
  await run(`
    const field = document.querySelector("#inspector .inspect-source textarea");
    field.focus();
    field.value = field.value.replace("sin(", "cos(");
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", metaKey: true, bubbles: true }));
  `);
  await waitFor(() => wave.getText() === original.toString().replace("sin(", "cos(")
    && contains(view, expression.replace("sin(", "cos(")), "Inspector applies only the selected function");
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => wave.getText() === original.toString() && contains(view, expression), "undo source block edit");
  await clickNode(view, "0.01");
  assert(await run(`
    document.querySelector("#close-inspector").click();
    return document.querySelector("#inspector").hidden && document.activeElement.id === "details"
      && document.querySelector("#details").getAttribute("aria-pressed") === "false";
  `));
  console.log("SHADER_GRAPH_INSPECTOR passed source location, reset, apply, undo and keyboard focus");
}

async function exerciseSubgraphs(view, wave, original) {
  const run = code => view.evaluate("(() => {" + code + "})()");
  const click = selector => run("document.querySelector(" + JSON.stringify(selector) + ").click()");
  const wait = (condition, title) => waitFor(() => run("return !document.querySelector('#status').textContent.includes('Updating') && (" + condition + ")"), title);
  const dialog = "#subgraph-editor";
  const action = (selector, name) => run(`
    const b = [...document.querySelectorAll(${JSON.stringify(selector + " button")})].find(b => b.textContent === ${JSON.stringify(name)});
    if (!b) throw Error("Missing " + ${JSON.stringify(name)});
    b.click();
  `);
  const field = (label, value) => run(`document.querySelector('#subgraph-editor [aria-label="${label}"]').value = ${JSON.stringify(value)}`);
  const confirm = async snippet => {
    const before = wave.getText();
    await action(dialog, "Preview");
    await wait(`document.querySelector("#subgraph-editor pre:last-of-type")?.textContent.includes(${JSON.stringify(snippet)})`, "preview " + snippet);
    assert.equal(wave.getText(), before);
    await action(dialog, "Apply to GLSL");
    await waitFor(() => wave.getText().includes(snippet), "apply " + snippet);
  };
  const source = await fs.readFile(path.join(path.dirname(wave.uri.fsPath), "subgraphs.glsl"), "utf8");
  const base = wave.version;
  await replace(wave, original.toString(), source);
  await clickNode(view, "signalA(x)", "function_call");
  await run(`document.querySelector('.node[data-label="cos(y)"]').dispatchEvent(new MouseEvent("click", { bubbles: true, shiftKey: true }))`);
  await wait("document.querySelector('#selection-count').textContent === '2 selected'", "select both call results");
  await click("#edit-selection");
  await click('[data-key="extract"]');
  await field("Function name", "waves");
  await confirm("float waves(float x, float y, out float tuaOut1)");
  await clickNode(view, "waves(x, y, b)", "function_call");
  await wait("document.querySelectorAll('.node[aria-pressed=true] .out').length === 2", "two result sockets");
  assert.equal(await run("return document.querySelectorAll('[data-family^=\"Subgraph \"]').length"), 0);
  await run(`if (document.querySelector("#inspector").hidden) document.querySelector("#details").click()`);
  await action("#inspector-body", "Add linked instance");
  await confirm("float tuaResult1 = waves(x, y, tuaOutput1);");
  await clickNode(view, "waves(x, y, tuaOutput1)", "function_call");
  await action("#inspector-body", "Edit interface");
  await field("Name of x", "y");
  await action(dialog, "Preview");
  await wait("!!document.querySelector('#subgraph-editor [role=alert]')?.textContent", "reject duplicate input");
  assert.equal(wave.version, base + 3);
  await field("Name of x", "phase");
  await confirm("float waves(float phase, float y, out float tuaOut1)");
  await wait(`document.querySelectorAll('[data-family="Subgraph input"]').length === 2 && document.querySelectorAll('[data-family="Subgraph output"]').length === 2`, "helper boundary cards");
  await click("#subgraph-path button");
  await clickNode(view, "waves(x, y, tuaOutput1)", "function_call");
  await click('.node[aria-pressed=true] .drill');
  await clickNode(view, "signalA(phase)", "function_call");
  await click('.node[aria-pressed=true] .drill');
  await wait("document.querySelectorAll('#subgraph-path button').length === 2", "nested path");
  await click("#subgraph-path button:last-of-type");
  await wait(`document.querySelector('.node[aria-pressed=true]')?.dataset.label === "signalA(phase)"`, "return to nested call");
  await click("#subgraph-path button");
  await wait(`document.querySelector('.node[aria-pressed=true]')?.dataset.label === "waves(x, y, tuaOutput1)"`, "return to second instance");
  await replace(wave, "cos(y)", "sin(y)");
  await wait(`!!document.querySelector('.node[data-label="sin(y)"]')`, "shared definition refreshed");
  await clickNode(view, "waves(x, y, tuaOutput1)", "function_call");
  await action("#inspector-body", "Detach instance");
  await field("Function name", "privateWaves");
  await confirm("privateWaves(x, y, tuaOutput1)");
  await replace(wave, "tuaPrivate1(phase)", "tuaPrivate1(phase) * 0.75");
  await wait(`!!document.querySelector('.node[data-label="0.75"]')`, "private gain refreshed");
  await run(`
    const port = document.querySelector('.node[data-label="privateWaves(x, y, tuaOutput1)"] [aria-label^="Return · output"]');
    port.focus();
    port.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    const rows = [...document.querySelectorAll("#wire-menu[open] section button")];
    const blue = rows.find(b => b.textContent.startsWith("Connect · ") && b.textContent.endsWith(" · Z"));
    if (!blue) throw Error("Missing blue input " + rows.map(b => b.textContent).join(", "));
    blue.click();
  `);
  await waitFor(() => wave.getText().includes("vec4(a, b, tuaResult1, 1.0)"), "wire the detached result to blue");
  await wait(`!!document.querySelector('.node[data-label="vec4(a, b, tuaResult1, 1.0)"]')`, "result wire refreshed");
  await clickNode(view, "privateWaves(x, y, tuaOutput1)", "function_call");
  assert(wave.getText().includes("float a = signalA(phase);"));
  assert.equal(wave.getText().split("extern number time;").length, 2);
  if (process.env.TUA_TEST_M5_OUTPUT) await fs.writeFile(process.env.TUA_TEST_M5_OUTPUT, wave.getText());
  await click('.node[aria-pressed=true] .drill');
  await wait("document.querySelector('#subgraph-path strong')?.textContent === 'privateWaves'", "detached definition");
  if (process.env.TUA_TEST_M5_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_M5_SCREENSHOT);
  // Open only the edited bytes under a fresh URI, with no layout or view state.
  const copy = vscode.Uri.joinPath(wave.uri, "..", "reopened.glsl");
  const layout = await vscode.commands.executeCommand("vscode.getEditorLayout");
  await fs.writeFile(copy.fsPath, wave.getText());
  await vscode.commands.executeCommand("vscode.openWith", copy, "tua.shaderGraph", vscode.ViewColumn.Three);
  const reopened = await graphViews("privateWaves(x, y, tuaOutput1)");
  try {
    assert(await contains(reopened[0], "waves(x, y, b)"));
    assert.equal(await reopened[0].evaluate(`document.querySelectorAll('.node[data-label="privateWaves(x, y, tuaOutput1)"] .out').length`), 2);
    assert.equal(await fs.readFile(copy.fsPath, "utf8"), wave.getText());
  } finally {
    for (const item of reopened) item.browser.dispose();
    const tab = vscode.window.tabGroups.all.flatMap(g => g.tabs).find(t => t.input?.uri?.fsPath === copy.fsPath);
    if (tab) await vscode.window.tabGroups.close(tab);
    await vscode.commands.executeCommand("vscode.setEditorLayout", layout);
  }
  await click("#subgraph-path button");
  await run(`if (document.querySelector("#palette").hidden) document.querySelector("#show-palette").click()`);
  await click('[data-item="custom"]');
  await field("Helper GLSL", "float tuaCurve1(float x){return tuaCurve1(x);}");
  await action(dialog, "Preview");
  await wait("!!document.querySelector('#subgraph-editor [role=alert]')?.textContent", "reject recursion");
  await field("Helper GLSL", "float tuaCurve1(float x){return cos(x);}");
  await confirm("float tuaCurve1(float x)");
  await wait("document.querySelector('#subgraph-path strong')?.textContent === 'tuaCurve1'", "custom helper");
  await click("#subgraph-path button");
  // Drag the helper call from the palette to blank canvas with pointer events.
  await run(`
    const row = document.querySelector('[data-item="call:tuaCurve1"]');
    const pane = document.querySelector(".react-flow__pane").getBoundingClientRect();
    let spot;
    for (const fx of [0.5, 0.7, 0.3, 0.85]) {
      for (const fy of [0.5, 0.3, 0.7]) {
        const x = pane.left + pane.width * fx;
        const y = pane.top + pane.height * fy;
        if (!spot && document.elementFromPoint(x, y)?.matches(".react-flow__pane")) spot = [x, y];
      }
    }
    if (!spot) throw Error("No blank canvas for the helper call");
    const start = row.getBoundingClientRect();
    const fire = (type, x, y) => row.dispatchEvent(new PointerEvent(type, {
      bubbles: true, pointerId: 1, pointerType: "mouse", button: 0,
      buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: y,
    }));
    fire("pointerdown", start.x + 6, start.y + 6);
    fire("pointermove", ...spot);
    fire("pointerup", ...spot);
  `);
  await confirm("float tuaResult2 = tuaCurve1(0.0);");
  await clickNode(view, "tuaCurve1(0.0)", "function_call");
  await action("#inspector-body", "Edit interface");
  await run(`
    const role = document.querySelector('#subgraph-editor [aria-label="Role of x"]');
    role.value = "control";
    role.dispatchEvent(new Event("change"));
  `);
  await field("Default for x", "0.625");
  await action(dialog, "Preview");
  await wait(`document.querySelector("#subgraph-editor pre:last-of-type")?.textContent.includes("tuaCurve1(0.0)")`,
    "creating a control keeps the original value");
  await action(dialog, "Back");
  await click('#subgraph-editor [aria-label="Replace existing values for x"]');
  await confirm("tuaCurve1(0.625)");
  await wait("document.querySelector('#subgraph-path strong')?.textContent === 'tuaCurve1'", "control annotation reopened");
  assert(wave.getText().includes("float /*tua:control=0.625*/ x"));
  const saved = wave.getText();
  await wait("document.querySelector('[data-family=\"Subgraph input\"]') && !document.querySelector('#subgraph-path').hidden", "custom input visible");
  await click('[data-family="Subgraph input"]');
  await action("#inspector-body", "Edit interface");
  const changeType = async type => {
    await field("Type of x", type);
    return run(`
      document.querySelector('#subgraph-editor [aria-label="Type of x"]').dispatchEvent(new Event("change"));
      const box = document.querySelector('#subgraph-editor [aria-label="Replace existing values for x"]');
      return [box.closest(".replace-arguments").hidden, box.checked,
        document.querySelector('#subgraph-editor [aria-label="Default for x"]').value];
    `);
  };
  assert.deepEqual(await changeType("bool"), [false, false, "false"]);
  await click('#subgraph-editor [aria-label="Replace existing values for x"]');
  assert.deepEqual(await changeType("float"), [true, false, "0.625"]);
  assert.deepEqual(await changeType("bool"), [false, false, "false"]);
  await action(dialog, "Cancel");
  assert.equal(wave.getText(), saved);
  await click("#subgraph-path button");
  await click("#show-palette");
  await click("#close-inspector");
  const changes = wave.version - base;
  assert.equal(changes, 11);
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  for (let i = 0; i < changes; i++) await vscode.commands.executeCommand("undo");
  await waitFor(() => wave.getText() === original.toString() && !wave.isDirty && contains(view, "0.01"), "undo each M5 edit");
  console.log("SHADER_GRAPH_M5 passed extraction, linked ports, interface preview, nested return, detachment, custom helper and undo");
}

async function exerciseControls(view, wave, original) {
  const run = code => view.evaluate("(() => {" + code + "})()");
  const click = selector => run("document.querySelector(" + JSON.stringify(selector) + ").click()");
  const wait = (condition, title) => waitFor(() => run("return !document.querySelector('#controls-body').inert && (" + condition + ")"), title);
  const row = name => '[data-parameter^="' + name + '"]';
  const action = (selector, text) => run(`
    const b = [...document.querySelectorAll(${JSON.stringify(selector + " button")})].find(b => b.textContent === ${JSON.stringify(text)});
    if (!b) throw Error("Missing " + ${JSON.stringify(text)} + " in " + document.querySelector("#controls-body").innerText);
    b.click();
  `);
  const dialog = "#parameter-dialog";
  const review = async (name, snippet) => {
    await run(`document.querySelector("#parameter-dialog input").value = ${JSON.stringify(name)}`);
    await action(dialog, "Preview");
    await wait(`document.querySelector("#parameter-dialog").innerText.includes(${JSON.stringify(snippet)})`, "preview " + snippet);
  };
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  const source = await fs.readFile(path.join(path.dirname(wave.uri.fsPath), "controls.glsl"), "utf8");
  const baseVersion = wave.version;
  await replace(wave, original.toString(), source);
  await clickNode(view, "0.125");
  await click('.node[aria-pressed=true] .preview-code');
  await wait("document.querySelector('.code-card pre')?.textContent === '0.125'", "pin the shared value");
  const viewport = () => run(`return [document.querySelector('.react-flow__viewport').style.transform,
    document.querySelector('.code-card').closest('.react-flow__node').style.transform, document.querySelector('.code-card pre').textContent]`);
  await new Promise(resolve => setTimeout(resolve, 300));
  const pinned = await viewport();
  await click("#details");
  await click("#controls-tab");
  const layout = await vscode.commands.executeCommand("vscode.getEditorLayout");
  try {
    await vscode.commands.executeCommand("vscode.setEditorLayout", {
      orientation: 0, groups: [{ size: 0.74 }, { size: 0.26 }],
    });
    await wait("innerWidth <= 670", "narrow Controls split");
    assert(await run(`
      const body = document.querySelector("#controls-body");
      const box = body.querySelector("input[type=search]").getBoundingClientRect();
      return body.clientHeight > 80 && body.scrollWidth <= body.clientWidth
        && document.querySelector("#inspector-body").getClientRects().length === 0
        && document.elementFromPoint(box.left + 5, box.top + 5)?.type === "search";
    `), "only Controls occupies the narrow panel and search is reachable");
  } finally {
    await vscode.commands.executeCommand("vscode.setEditorLayout", layout);
  }
  const size = () => run("return document.querySelector('#inspector').getBoundingClientRect().width + document.querySelector('#inspector').getBoundingClientRect().height");
  const before = await size();
  await run(`const grip = document.querySelector('#panel-grip');
    grip.dispatchEvent(new KeyboardEvent('keydown', { key: innerWidth <= 670 ? 'ArrowUp' : 'ArrowLeft', bubbles: true }));`);
  assert(await size() > before);
  assert.deepEqual(await viewport(), pinned);
  await click("#close-inspector");
  assert.deepEqual(await viewport(), pinned);
  await click("#details");
  const filter = value => run(`
    const field = document.querySelector("#controls-body input[type=search]");
    field.value = ${JSON.stringify(value)};
    field.dispatchEvent(new Event("input", { bubbles: true }));
  `);
  const groupState = () => run(`
    return [...document.querySelectorAll("#controls-body [data-group]")].map(g =>
      [g.dataset.group, g.open, [...g.querySelectorAll("section")].map(row => row.dataset.parameter)]);
  `);
  // A pixel-only shader offers "Add vertex stage…" (a section without a parameter).
  assert.deepEqual(await groupState(), [
    ["varyings", true, [null]],
    ["runtime", true, ["time"]],
    ["defaults", true, ["gain", "offset", "tint", "enabled"]],
    ["textures", true, ["noiseMap", "sprite"]],
  ]);
  await filter("sprite");
  await action(row("sprite"), "Show 1 use");
  assert.equal(await run("return document.querySelector('[data-parameter=sprite] mark').textContent"), "sprite");
  await action(row("sprite"), "Hide 1 use");
  await filter("");
  await click("[data-group=defaults] summary");
  await wait("!document.querySelector('[data-group=defaults]').open", "collapse defaults");
  await filter("OFFset vec2");
  assert.deepEqual(await groupState(), [["defaults", true, ["offset"]]]);
  await filter("not-a-binding");
  assert.equal(await run("return document.querySelector('#controls-body p').textContent"), "No matching controls.");
  await filter("");
  assert.equal((await groupState()).find(([group]) => group === "defaults")[1], false,
    "clearing a search restores the collapsed group");
  await click("[data-group=defaults] summary");
  await filter("gain");
  await action(row("gain"), "Show 2 uses");
  const uses = '[data-parameter=gain] .binding-uses button';
  assert.deepEqual(await run("return [...document.querySelectorAll('" + uses + " mark')].map(m => m.textContent)"), ["gain", "gain"]);
  for (const i of [0, 1]) {
    await click(uses + ":nth-child(" + (i + 1) + ")");
    const expected = wave.getText().indexOf("gain + gain") + 7 * i;
    await waitFor(() => {
      const editor = vscode.window.activeTextEditor;
      return editor?.document === wave && wave.offsetAt(editor.selection.start) === expected
        && editor.document.getText(editor.selection) === "gain";
    }, "open exact gain read " + (i + 1));
  }
  await click("#inspect-tab");
  await click("#controls-tab");
  assert.equal(await run("return document.querySelector('#controls-body input[type=search]').value"), "gain");
  assert(await run("return !!document.querySelector('[data-parameter=gain] .use-toggle[aria-expanded=true]')"));
  await filter("");
  const scroll = await run("const body = document.querySelector('#controls-body'); body.scrollTop = 100; return body.scrollTop");
  assert(scroll > 0);
  await click("#inspect-tab");
  await click("#controls-tab");
  assert.equal(await run("return document.querySelector('#controls-body').scrollTop"), scroll);
  assert.deepEqual(await viewport(), pinned);
  assert.equal(wave.version, baseVersion + 1, "grouping and navigation create no edits");
  if (process.env.TUA_TEST_CONNECTIONS) {
    await run("document.querySelector('#controls-body').scrollTop = 0");
    await captureEvidence(wave, process.env.TUA_TEST_CONNECTIONS + "-groups.png");
  }
  console.log("SHADER_GRAPH_GROUPS passed grouped search, collapse, exact same-line reads and return state");
  await click('.code-card [aria-label="Remove preview"]');
  await action(row("gain"), "Expose as extern");
  await review("amount", 'shader:send("amount", 0.125)');
  assert(wave.getText().includes("const float gain"));
  await action(dialog, "Apply to GLSL");
  await wait("document.querySelectorAll('[data-uniform=amount]').length === 1 && !!document.querySelector('[data-parameter=amount]')", "one shared extern card");
  assert(wave.getText().includes("amount + amount"));
  await action(row("amount"), "Show 2 uses");
  assert.equal(await run("return document.querySelectorAll('[data-parameter=amount] .binding-uses button').length"), 2);
  await filter("offset");
  const set = (prefix, label, value) => run(`
    const input = document.querySelector(${JSON.stringify(row(prefix) + ' [aria-label="' + label + '"]')});
    input.value = ${JSON.stringify(value)};
    input.dispatchEvent(new Event("change", { bubbles: true }));`);
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const targets = await (await fetch("http://127.0.0.1:" + port + "/json/list")).json();
  const page = targets.find(t => t.type === "page" && t.url.includes("workbench"));
  const keyboard = await BrowserSession.connect(page.webSocketDebuggerUrl);
  try {
    await keyboard.send("Emulation.setFocusEmulationEnabled", { enabled: true });
    // Show uses moves focus to the GLSL editor. Return to the graph
    // before sending native keystrokes through the workbench.
    await vscode.commands.executeCommand("workbench.action.focusSecondEditorGroup");
    await waitFor(() => vscode.window.tabGroups.activeTabGroup.activeTab?.input?.viewType === "tua.shaderGraph", "refocus graph");
    await run(`const x = document.querySelector('[data-parameter=offset] [aria-label="X"]');
      x.focus();
      x.select();`);
    await keyboard.send("Input.insertText", { text: "0.08" });
    for (const type of ["keyDown", "keyUp"]) {
      await keyboard.send("Input.dispatchKeyEvent", { type, key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 });
    }
    await waitFor(() => contains(view, "vec2(0.08, 0.0200)"), "preserve Y token");
    // Controls redraws after the edit and then restores focus to Y.
    await waitFor(() => run("return document.activeElement.getAttribute('aria-label') === 'Y'"), "keep keyboard focus on Y")
      .catch(async error => {
        throw new Error(error.message + " · " + await run("return document.activeElement.outerHTML.slice(0, 180)"));
      });
    await run("document.activeElement.blur()");
  } finally {
    keyboard.dispose();
  }
  // Issue both changes in the same turn, before the first LSP reply.
  await run(`
    const row = document.querySelector('[data-parameter=offset]');
    for (const [axis, value] of [["X", "0.250"], ["Y", "0.26"]]) {
      const input = row.querySelector('[aria-label="' + axis + '"]');
      input.value = value;
      input.dispatchEvent(new Event("change", { bubbles: true }));
    }
  `);
  await waitFor(() => contains(view, "vec2(0.250, 0.26)"), "both overlapping vector edits");
  assert(wave.getText().includes("vec2(0.250, 0.26)"));
  await set("offset", "X", "0.08");
  await waitFor(() => contains(view, "vec2(0.08, 0.26)"), "restore X");
  await set("offset", "Y", "0.0200");
  await waitFor(() => contains(view, "vec2(0.08, 0.0200)"), "restore sample offset");
  await filter("");
  await set("tint", "RGB", "#000000");
  await waitFor(() => contains(view, "vec4(0.0, 0.0, 0.0, 0.7500)"), "black tint before overlapping picks");
  const blackVersion = wave.version;
  await run(`
    const picker = document.querySelector('[data-parameter=tint] input[type=color]');
    for (const color of ["#ff0000", "#00ff00"]) {
      picker.value = color;
      picker.dispatchEvent(new Event("change", { bubbles: true }));
    }
  `);
  await waitFor(() => wave.version === blackVersion + 2, "both color choices applied");
  const love = process.env.TUA_LOVE_BIN || process.env.TUA_TEST_SHADER_LOVE;
  if (love) require("../../shader-controls-love").checkGreenTint(wave.getText(), love);
  await waitFor(() => contains(view, "vec4(0.0, 1.0, 0.0, 0.7500)"), "green after red with untouched alpha");
  await set("tint", "RGB", "#66ff00");
  await waitFor(() => contains(view, "vec4(0.4, 1.0, 0.0, 0.7500)"), "preserve alpha token");
  await set("tint", "W / A", "0.6");
  await waitFor(() => contains(view, "vec4(0.4, 1.0, 0.0, 0.6)"), "edit translucent alpha");
  await action(row("time"), "Rename");
  await review("clockTime", "Shader:send");
  assert.match(await run("return document.querySelector('#parameter-dialog').innerText"), /shader-graph-reference\.luau:2/);
  await action(dialog, "Cancel");
  await action(row("noiseMap"), "Choose noise");
  await wait("!!document.querySelector('#parameter-dialog select')", "resolved project images");
  await run("document.querySelector('#parameter-dialog select').value = 'detail.png'");
  await action(dialog, "Show binding");
  await wait(`document.querySelector('#parameter-dialog').innerText.includes('shader:send("noiseMap", love.graphics.newImage("detail.png"))')`, "image binding");
  await action(dialog, "Done");
  await action(row("noiseMap"), "Choose noise");
  await wait("!!document.querySelector('#parameter-dialog select')", "reload project images");
  const image = path.join(path.dirname(wave.uri.fsPath), "detail.png");
  const bytes = await fs.readFile(image);
  try {
    await run("document.querySelector('#parameter-dialog select').value = 'detail.png'");
    await fs.unlink(image);
    await action(dialog, "Show binding");
    await wait("document.querySelector('#parameter-dialog').innerText.includes('missing')", "reject missing texture");
    await action(dialog, "Cancel");
  } finally { await fs.writeFile(image, bytes); }
  await action(row("amount"), "Show card");
  await wait("!!document.querySelector('[data-uniform=amount][aria-pressed=true]')", "select the extern card");
  if (process.env.TUA_TEST_M4_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_M4_SCREENSHOT);
  await action(row("amount"), "Demote");
  await review("0.125", "0.125 + 0.125");
  await action(dialog, "Apply to GLSL");
  await wait("!document.querySelector('[data-parameter=amount]') && !!document.querySelector('[data-parameter=\"0.125\"]')", "demote every use");
  assert(wave.getText().includes("0.125 + 0.125"));
  assert(!wave.getText().includes("amount"));
  if (process.env.TUA_TEST_M4_OUTPUT) await fs.writeFile(process.env.TUA_TEST_M4_OUTPUT, wave.getText());
  const families = ["float", "vec2", "vec3", "vec4", "vec4", "bool", "float", "float", "vec2", "Image", "Image"];
  for (const [index, type] of families.entries()) {
    await action("#controls-body", "+ Parameter");
    await run(`const select = document.querySelector('#parameter-dialog select');
      select.selectedIndex = ${index};
      select.dispatchEvent(new Event('change'));`);
    const name = "param" + index;
    await review(name, "extern " + (type === "float" ? "number" : type) + " " + name + ";");
    await action(dialog, "Apply to GLSL");
    await wait(`!!document.querySelector('[data-uniform=${name}]') && !!document.querySelector('[data-parameter=${name}]')`, "create " + name);
  }
  await action(row("noiseMap"), "Sample at UV");
  await wait("!!document.querySelector('.draft[data-label=\"Sample Texture\"] .unlink')", "sample linked Image at UV");
  await run(`const graph = document.querySelector("#graph");
    graph.focus();
    graph.dispatchEvent(new KeyboardEvent("keydown", { key: "Delete", bubbles: true }));`);
  await wait("!document.querySelector('.draft')", "discard sample draft");
  await click("#inspect-tab");
  await click("#close-inspector");
  const changes = wave.version - baseVersion;
  assert.equal(changes, 13 + families.length);
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  for (let i = 0; i < changes; i++) await vscode.commands.executeCommand("undo");
  await waitFor(() => wave.getText() === original.toString() && !wave.isDirty && contains(view, "0.01"), "undo each M4 edit");
  console.log("SHADER_GRAPH_M4 passed pinned preview, resize, shared extern, Tab focus, overlapping vector edits, RGBA, send warning, texture picker, missing image, demotion and undo");
}

async function checkToolbar(view) {
  const result = await view.evaluate(`(() => {
    const header = document.querySelector("header");
    const controls = [...header.querySelectorAll("button, select")];
    const bounds = controls.map(control => control.getBoundingClientRect());
    return {
      accessible: controls.every(control => control.getAttribute("aria-label") && control.title),
      fits: bounds.every(rect => rect.width > 0 && rect.left >= 0 && rect.right <= innerWidth),
      rows: new Set(bounds.map(rect => Math.round(rect.top))).size,
      width: innerWidth
    };
  })()`);
  assert(result.accessible, "compact toolbar actions have names and tooltips");
  assert(result.fits, "all toolbar controls fit at " + result.width + " px");
  assert(result.rows <= (result.width <= 510 ? 2 : 1), "prevent stray toolbar rows at " + result.width + " px");
}

async function verifyShaderGraph(fixtures) {
  const reference = await vscode.workspace.openTextDocument(fixtures.shaderGraphReference);
  const wave = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
  const original = await fs.readFile(wave.uri.fsPath);
  await openReference(reference, "wave.glsl");
  const [first] = await graphViews("0.01");
  try {
    assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
    assert.equal(wave.isDirty, false);
    await waitFor(() => first.evaluate("!!document.querySelector('.react-flow__edge.expression path')"
      + " && !!document.querySelector('.react-flow__node .source.connectable')"), "React Flow wires and numeric handles");
    await clickNode(first, "0.01");
    await waitFor(() => first.evaluate("document.querySelector('[aria-label=\"GLSL numeric literal\"]')?.value === '0.01'"), "editable wave node");
    await checkToolbar(first);
    await require("./shader-themes")(first, async name => {
      const prefix = process.env.TUA_TEST_THEME_SCREENSHOT;
      if (prefix) await captureEvidence(wave, prefix + "-" + name + ".png");
    });
    assert.equal(wave.isDirty, false, "changing themes leaves the shader untouched");
    await require("./shader-themes").values(first, wave, original, { replace, contains });
    await require("./shader-colors")(first, wave, original);
    await require("./shader-wiring")(first, wave, original, { replace, contains });
    await clickNode(first, "0.01");
    await exerciseInspector(first, wave, original);
    try {
      await exerciseSubgraphs(first, wave, original);
    } catch (error) {
      console.log("SHADER_M5_FAILURE", await first.evaluate("JSON.stringify(['#status','#subgraph-editor','#subgraph-path','#selection-count','#inspector-body'].map(s => document.querySelector(s)?.innerText.slice(0,400)))"));
      throw error;
    }
    try {
      await exerciseControls(first, wave, original);
    } catch (error) {
      console.log("SHADER_M4_FAILURE", await first.evaluate("JSON.stringify(['#status','#parameter-dialog','#controls-body'].map(s => document.querySelector(s)?.innerText.slice(0,800)))"));
      throw error;
    }
    await captureEvidence(wave);
    if (process.env.TUA_TEST_PANEL_SCREENSHOT) {
      await first.evaluate("document.getElementById('show-palette').click()");
      await waitFor(() => first.evaluate("!!document.querySelector('#palette-items [data-item=sin]')"), "palette loaded");
      await captureEvidence(wave, process.env.TUA_TEST_PANEL_SCREENSHOT);
      await first.evaluate("document.getElementById('close-palette').click()");
    }
    const layout = path.join(path.dirname(fixtures.configPath), "shader-graphs", "wave.glsl.tuashader");
    await exerciseFlow(first, wave, original, layout);
    await exercisePalette(first, wave, original);
    await exercisePresets(first, wave, original);
    await require("./shader-wiring").parameters(first, wave, original, { replace, contains });
    await clickNode(first, "0.01");
    await waitFor(() => first.evaluate("document.querySelector('[aria-label=\"GLSL numeric literal\"]')?.value === '0.01'"),
      "inspector ready after gesture undo");
    await editValue(first, "0.01", "0.99", "Escape");
    assert.equal(wave.isDirty, false);
    await editValue(first, "0.01", "0.02", "Enter");
    await waitFor(() => wave.getText() === original.toString().replace("0.01", "0.02"), "exact unsaved wave patch");
    assert.equal(wave.isDirty, true);
    assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);

    const source = await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => wave.getText() === original.toString(), "undo graph patch in source");
    await vscode.commands.executeCommand("redo");
    await waitFor(() => wave.getText().includes("0.02"), "redo graph patch in source");
    await waitFor(() => contains(first, "0.02"), "redo refreshes the graph");
    await clickNode(first, "0.02");
    await first.evaluate("document.getElementById('details').click()");
    await waitFor(() => first.evaluate("!!document.querySelector('[aria-label=\"Numeric input source\"]')"),
      "numeric reconnection available after redo");
    await first.evaluate(`document.querySelector('#inspector [aria-label="Reconnect Input"]').click()`);
    await waitFor(() => wave.getText() === original.toString().replace("0.01", "20.0"), "reconnect patches one literal");
    await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => wave.getText().includes("0.02"), "undo reconnect in source");
    await first.evaluate("document.getElementById('details').click()");
    await vscode.commands.executeCommand("vscode.openWith", wave.uri, "tua.shaderGraph", vscode.ViewColumn.Three);
    const splits = await graphViews("0.02", 2);
    try {
      const [left, right] = splits;
      await Promise.all(splits.map(checkToolbar));
      const version = wave.version;
      await left.evaluate(`(() => {
        document.getElementById("show-palette").click();
        document.querySelector("[aria-label='Add texture_coords at center']").click();
      })()`);
      await Promise.all(splits.map(view => waitFor(() => contains(view, "vec2 texture_coords"), "placed parameter in both splits")));
      await waitFor(() => left.evaluate(`!!document.querySelector('.node[data-label="vec2 texture_coords"][aria-pressed=true]')`),
        "focused parameter in the originating split");
      assert.equal(wave.version, version, "shared parameter placement leaves the GLSL version intact");
      await left.evaluate(`(() => {
        if (document.getElementById("palette").hidden) document.getElementById("show-palette").click();
        document.querySelector("[aria-label='Add Float Constant at center']").click();
      })()`);
      await Promise.all(splits.map(view => waitFor(() => contains(view, "Float Constant"), "draft in both splits")));
      assert(await left.evaluate(`document.getElementById("palette").hidden ||
        document.getElementById("graph").clientWidth >= 300`), "leave space to edit the placed draft");
      await editValue(left, "0.0", "0.125", "Enter");
      await waitFor(() => right.evaluate("document.querySelector('.draft input')?.value === '0.125'"), "other split receives the draft value");
      await right.evaluate("document.querySelector('.draft button').click()");
      await Promise.all(splits.map(view => waitFor(async () => !await contains(view, "Float Constant"), "discard in both splits")));
      assert.equal(wave.getText(), original.toString().replace("0.01", "0.02"));
      await left.evaluate("document.getElementById('close-palette').click(); document.getElementById('details').click()");
      console.log("SHADER_GRAPH_DRAFT_SPLITS passed center placement, shared value and discard");
      await first.evaluate(`(() => {
        const field = Array.from(document.querySelectorAll(".scalar")).find(item => item.value === "0.02");
        field.focus();
        field.value = "0.99";
      })()`);
      await replace(wave, "0.02", "0.03");
      await Promise.all(splits.map(view => waitFor(() => contains(view, "0.03"), "unsaved source edit visible in graph split")));

      assert.equal(wave.getText(), original.toString().replace("0.01", "0.03"));
      await waitFor(() => first.evaluate("Array.from(document.querySelectorAll('.scalar')).some(input => input.value === '0.03')"),
        "newer source replaces an uncommitted inline draft");
      await clickNode(first, "0.03");
      await first.evaluate(`(() => {
        const active = document.activeElement;
        active.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }));
      })()`);
      assert.notEqual(await first.evaluate("document.activeElement.dataset.label"), "0.03");
      await clickNode(first, "0.03");
      await first.evaluate("document.getElementById('details').click()");
      assert(await first.evaluate(`(() => {
        const body = document.getElementById("inspector-body");
        const graph = document.getElementById("graph").getBoundingClientRect();
        const panel = document.getElementById("inspector").getBoundingClientRect();
        return body.scrollWidth <= body.clientWidth && panel.width > 0 &&
          (innerWidth <= 670 ? panel.top >= graph.bottom : panel.left >= graph.right);
      })()`), "Inspector fits alongside or below the split canvas");
      if (process.env.TUA_TEST_NARROW_SCREENSHOT) await captureEvidence(wave, process.env.TUA_TEST_NARROW_SCREENSHOT);
      await first.evaluate(`document.querySelector('#inspector [aria-label="Open Source"]').click()`);
      await waitFor(() => source.document.getText(source.selection) === "0.03", "graph navigates to exact GLSL range");
      await first.evaluate("document.getElementById('details').click()");
      await vscode.commands.executeCommand("tua.openShaderGraph");
      await waitFor(() => first.evaluate("document.querySelector('.node[aria-pressed=true]')?.dataset.label === '0.03'"), "shader cursor reveals graph node");

      await replace(wave, "uv.x +=", "uv.x += (");
      // The header names the state; a sticky toast explains how to recover.
      await waitFor(() => first.evaluate("document.getElementById('status').textContent === 'Incomplete GLSL'"
        + " && document.getElementById('toast').dataset.sticky === 'true'"
        + " && document.getElementById('toast-text').textContent.includes('Edit a source block')"), "malformed shader graph recovers structure");
      await replace(wave, "uv.x += (", "uv.x +=");
      await waitFor(() => first.evaluate(
        "/^[0-9]+ nodes$/.test(document.getElementById('status').textContent)"
        + " && document.getElementById('toast').dataset.open === 'false'"
        + " && Array.from(document.querySelectorAll('.node')).some(n => n.dataset.label === '0.03')"),
      "repaired syntax refreshes the graph");

      // Each split has its own viewport. Bring the same literal on screen before
      // enlarging the shader so this measures a visible edit in both panels.
      for (const view of splits) {
        await view.evaluate("document.getElementById('zoom-reset').click()");
        await clickNode(view, "0.03");
        await waitFor(() => view.evaluate(`(() => {
          const bounds = document.getElementById("graph").getBoundingClientRect();
          const rect = document.querySelector('.node[aria-pressed=true]').getBoundingClientRect();
          return rect.left >= bounds.left && rect.right <= bounds.right && rect.top >= bounds.top && rect.bottom <= bounds.bottom;
        })()`), "edited node in the visible viewport");
      }
      const helpers = Array.from({ length: 25 }, (_, i) =>
        "float helper" + i + "(float x) { for (int j = 0; j < 3; ++j) { if (j > 1) break; x += 0.25; } return x; }"
      ).join(wave.eol === vscode.EndOfLine.CRLF ? "\r\n" : "\n");
      const last = "return Texel(texture, uv) * color;";
      const ending = wave.getText().slice(wave.getText().indexOf(last));
      const largeEnding = ending + helpers;
      await replace(wave, ending, largeEnding);
      await Promise.all(splits.map(view => waitFor(() => view.evaluate(
        "Number(document.getElementById('status').dataset.sourceNodes) >= 1000"
        + " && parseInt(document.getElementById('status').textContent) > 250"
        + " && document.querySelectorAll('.react-flow__node').length < 250"
        + " && Array.from(document.querySelectorAll('.node')).some(n => n.dataset.label === '0.03')"),
      "large graphs only mount the visible area")));
      console.log("SHADER_GRAPH_SPLITS", await Promise.all(splits.map(view => view.evaluate(
        "[document.getElementById('status').textContent, document.querySelectorAll('.react-flow__node').length]"))));
      await replace(wave, "0.03", "0.10");
      for (let digit = 1; digit <= 8; ++digit) await replace(wave, "0.1" + (digit - 1), "0.1" + digit);
      const start = performance.now();
      await Promise.all(splits.map(view => waitFor(() => contains(view, "0.18"), "both splits render the latest edit", 5000)));
      console.log("SHADER_GRAPH_VISIBLE_SETTLE_MS " + Math.round(performance.now() - start));

      await replace(wave, largeEnding, ending);
      await replace(wave, "Texel(texture, uv)", "invalidWaveCall(texture, uv)");
      await waitFor(() => first.evaluate("Array.from(document.querySelectorAll('.node.diagnostic'))"
        + ".some(node => node.textContent.includes('invalidWaveCall'))"), "stock validator diagnostic appears on the invalid call's node", 20000);
      await first.evaluate("document.querySelector('.node.diagnostic').click()");
      await waitFor(() => first.evaluate("!!document.querySelector('#inspector:not([hidden]) .inspect-diagnostics li')"),
        "selected node shows its diagnostic in the Inspector");
      await replace(wave, "invalidWaveCall(texture, uv)", "Texel(texture, uv)");
      await waitFor(() => first.evaluate("!document.querySelector('.node.diagnostic')"), "fixed shader clears validator marker");

      await clickNode(first, "0.18");
      await waitFor(() => first.evaluate("!!document.querySelector('[aria-label=\"Move node right\"]')"), "layout action becomes available");
      const expectedX = Object.values(JSON.parse(await fs.readFile(layout, "utf8")).positions)[0].x + 24;
      await first.evaluate("document.querySelector('[aria-label=\"Move node right\"]').click()");
      await waitFor(async () => Object.values(JSON.parse(await fs.readFile(layout, "utf8")).positions)
        .some(point => point.x === expectedX), "keyboard movement updates layout metadata");
      await waitFor(() => first.evaluate(`document.querySelector('#inspector [aria-label="X offset"]')?.value === "${expectedX}"`),
        "Inspector offset follows the layout file");
      await first.evaluate(`[...document.querySelectorAll('.inspect-layout button')].find(b => b.textContent === 'Reset position').click()`);
      await waitFor(() => first.evaluate(`[...document.querySelectorAll('.inspect-layout output')].map(el => el.value).join(",") === "0,0"`),
        "Inspector can reset both offsets without editing GLSL");
      assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
      assert(await wave.save());
      assert.deepEqual(await fs.readFile(wave.uri.fsPath), Buffer.from(original.toString().replace("0.01", "0.18")));
    } finally {
      for (const view of splits) view.browser.dispose();
    }
  } finally {
    first.browser.dispose();
  }

  await openReference(reference, "macro.glsl");
  const macro = await vscode.workspace.openTextDocument(fixtures.shaderGraphMacro);
  const originalMacro = macro.getText();
  const selected = "WAVE_GAIN(sin(uv.y * 20.0 + time))";
  const [view] = await graphViews(selected);
  try {
    await clickNode(view, selected, "function_call");
    await view.evaluate("Array.from(document.querySelectorAll('#inspector button')).find(button => button.textContent === 'Check Inline Macro').click()");
    await waitFor(() => view.evaluate("document.getElementById('preview').open"), "macro patch confirmation dialog");
    assert.equal(macro.getText(), originalMacro);
    await replace(macro, "* 0.01)", "* 0.012)");
    await waitFor(() => view.evaluate("!document.getElementById('preview').open"), "newer macro definition closes the stale preview");
    assert(macro.getText().includes(selected));
    await waitFor(() => view.evaluate("/^[0-9]+ nodes$/.test(document.getElementById('status').textContent)"),
      "graph shows the newer macro definition");
    await clickNode(view, selected, "function_call");
    await view.evaluate("Array.from(document.querySelectorAll('#inspector button')).find(button => button.textContent === 'Check Inline Macro').click()");
    await waitFor(() => view.evaluate("document.getElementById('preview').open"), "current macro patch confirmation");
    assert(await view.evaluate("document.getElementById('patch').textContent.includes('0.012')"));
    // The previous preview's queued close must not cancel this expansion.
    await view.evaluate("document.getElementById('preview').dispatchEvent(new Event('close'))");
    await view.evaluate("document.querySelector('#preview button[value=apply]').click()");
    await waitFor(() => !macro.getText().includes(selected), "single-invocation macro patch applied");
    assert(macro.getText().startsWith("#define WAVE_GAIN(x) ((x) * 0.012)"));
    assert(await macro.save());
    if (process.env.TUA_TEST_SHADER_OUTPUT) await fs.copyFile(macro.uri.fsPath, process.env.TUA_TEST_SHADER_OUTPUT);
  } finally {
    view.browser.dispose();
  }
  console.log("SHADER_GRAPH_INSTALLED passed inline values, wire fan-out, disconnect, stale drafts, Luau resolution, wave round trip, two splits, undo/redo, recovery, navigation, diagnostics, layout, and confirmation");
}

module.exports = { verifyShaderGraph, graphViews, openReference, captureEvidence, clickNode, replace };
