"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const { pointerTools } = require("./shader-wiring");

module.exports = async function shaderNotes(fixtures, { graphViews, openReference, captureEvidence }) {
  const sample = path.resolve(__dirname, "../../../../../examples/features/src/assets/astronaut.glsl");
  const original = await fs.readFile(sample, "utf8");
  await fs.writeFile(fixtures.shaderGraphWave, original);
  const reference = await vscode.workspace.openTextDocument(fixtures.shaderGraphReference);
  const file = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
  await openReference(reference, "wave.glsl");
  const [view] = await graphViews("vec2(0.5, 0.39)");
  const { browser, run, frames, click, wait } = await pointerTools(view);
  const shortcut = key => run(`
    const graph = document.getElementById("graph");
    graph.focus();
    graph.dispatchEvent(new KeyboardEvent("keydown", { key: ${JSON.stringify(key)}, ctrlKey: true, bubbles: true }));
  `);
  const find = async () => {
    await click("#find-nodes");
    await wait("document.activeElement.id === 'find-query'", "keyboard focus in Find");
  };
  try {
    await vscode.commands.executeCommand("workbench.action.closeSidebar");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    await vscode.commands.executeCommand("vscode.setEditorLayout", {
      orientation: 0, groups: [{ size: 0.3 }, { size: 0.7 }],
    });
    await frames();
    if (await run("return !document.querySelector('#palette').hidden")) await click("#close-palette");
    await click("#fit");
    await frames();
    const search = async text => {
      await find();
      await run(`
        const field = document.querySelector("#find-query");
        field.value = ${JSON.stringify(text)};
        field.dispatchEvent(new Event("input", { bubbles: true }));
      `);
      await frames();
      await click("#find-results [aria-current=true]");
      await frames();
    };
    await search("p");
    if (await run("return document.querySelector('#inspector').hidden")) await click("#details");
    await wait("!!document.querySelector('.inspect-notes')", "details on compact subtraction");
    const edit = (selector, value) => run(`
      const field = document.querySelector(${JSON.stringify(selector)});
      field.focus();
      field.value = ${JSON.stringify(value)};
      field.dispatchEvent(new Event("input", { bubbles: true }));
    `);
    const label = "Sprite offset";
    const description = "Center the astronaut.\nKeep <uv> & crop aligned.";
    await edit(".inspect-notes input", label);
    await edit(".inspect-notes textarea", description);
    await click(".inspect-notes button");
    const card = ".node[aria-pressed=true]";
    await wait(`document.querySelector('${card} strong')?.textContent === "Sprite offset"`, "custom title on card");
    const layout = path.join(path.dirname(fixtures.configPath), "shader-graphs", "wave.glsl.tuashader");
    const saved = JSON.parse(await fs.readFile(layout, "utf8"));
    assert.deepEqual(Object.values(saved.annotations), [{ label, description }]);
    assert.equal(file.isDirty, false);
    assert.equal(file.getText(), original);
    assert.equal(await fs.readFile(fixtures.shaderGraphWave, "utf8"), original);
    await click("#close-inspector");
    await search("crop aligned");
    await click(card + " .node-note");
    await wait("document.activeElement.matches('.inspect-notes textarea')", "description shortcut opens Inspector");
    assert.equal(await run("return document.activeElement.value"), description);
    assert.equal(await run("return document.querySelector('.inspect-notes input').value"), label);
    if (process.env.TUA_TEST_SHADER_SCREENSHOT) await captureEvidence(file);
    console.log("SHADER_NOTES passed card title, note button, Find, layout persistence and unchanged source");
    await shortcut("d");
    await wait("document.querySelector('.draft strong')?.textContent === 'Sprite offset'", "duplicate named subtraction");
    assert.equal(await run("return document.querySelector('.draft .node-note').title"), description);
    await shortcut("Delete");
    await wait("!document.querySelector('.draft')", "discard duplicate");
    assert.equal(file.getText(), original);
    await run("document.querySelector('.node-note').click()");
    await wait("document.querySelector('.inspect-rename input')?.value === 'p'", "local GLSL name");
    await edit(".inspect-rename input", "center");
    await click(".inspect-rename button");
    await wait("document.querySelector('#toast-text').textContent.includes('unused')", "reject existing name");
    assert.equal(file.getText(), original);
    await edit(".inspect-rename input", "relativeUV");
    await click(".inspect-rename button");
    const renamed = original.replace(/\bp\b/g, "relativeUV");
    await waitFor(() => file.getText() === renamed, "rename declaration and resolved reads together");
    await wait("document.querySelector('.node-note')?.closest('.node').querySelector('.result-field')?.value === 'relativeUV'",
      "note and label stay on the renamed calculation");
    assert.equal(await fs.readFile(fixtures.shaderGraphWave, "utf8"), original);
    async function undo() {
      await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
      await vscode.commands.executeCommand("undo");
      await waitFor(() => file.getText() === original, "one undo restores exact source");
    }
    await undo();
    await wait("document.querySelector('.node-note')?.closest('.node').querySelector('.result-field')?.value === 'p'",
      "undo retains details");
    console.log("SHADER_RENAME passed name collision, local rename, unchanged disk, note retention and undo");
    await run(`
      if (document.querySelector("#palette").hidden) document.querySelector("#show-palette").click();
      document.querySelector("[aria-label='Add Float Constant at center']").click();
    `);
    await wait("!!document.querySelector('[aria-label=\"Draft result name\"]')", "draft name in Inspector");
    await edit(".inspect-rename input", "offsetAmount");
    await click(".inspect-rename button");
    await wait("document.querySelector('.draft .result-field')?.value === 'offsetAmount'", "named draft");
    assert.equal(file.getText(), original);
    await run('document.querySelector(".draft [aria-label=\'Discard draft\']").click()');
    await wait("!document.querySelector('.draft')", "draft discarded");
    const source = "extern number amount;\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 screen) { return c * amount; }";
    const editShader = new vscode.WorkspaceEdit();
    editShader.replace(file.uri, new vscode.Range(file.positionAt(0), file.positionAt(original.length)), source);
    await vscode.workspace.applyEdit(editShader);
    await wait("!!document.querySelector('[data-uniform=amount]')", "extern card");
    await annotate('[data-label="c * amount"]', "Shaded color", "Apply lighting");
    await annotate("[data-uniform=amount]", "Gain", "Light level");
    await wait("!!document.querySelector('.inspect-rename > button')", "rename binding offered");
    await click(".inspect-rename > button");
    await edit("#parameter-dialog input", "power");
    await click("#parameter-dialog .primary");
    await wait("document.querySelector('#parameter-dialog').innerText.includes('Shader:send')", "game-side warning");
    assert.equal(file.getText(), source);
    await click("#parameter-dialog .primary");
    await waitFor(() => file.getText() === source.replaceAll("amount", "power"), "confirm uniform rename");
    const bindingNotes = name => `document.querySelector('[data-uniform="${name}"] .node-note')?.title === "Light level"
      && document.querySelector('[data-label="c * ${name}"] .node-note')?.title === "Apply lighting"`;
    await wait(bindingNotes("power"), "rename preserves notes on the extern and its consumer");
    await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => file.getText() === source, "undo extern rename");
    await wait(bindingNotes("amount"), "undo restores both extern notes");
    const afterRename = JSON.parse(await fs.readFile(layout, "utf8"));
    await undo();
    console.log("SHADER_RENAME passed draft naming and confirmed extern rename with game-side warning");

    // Connect an annotated two-node chain, including a normally inline
    // literal and a named initializer emitted before its destination.
    async function annotate(selector, title, note) {
      await run(`document.querySelector(${JSON.stringify(selector)}).click()`);
      await edit(".inspect-notes input", title);
      await edit(".inspect-notes textarea", note);
      await click(".inspect-notes button");
      await wait(`document.querySelector('${selector} .node-note')?.title === ${JSON.stringify(note)}`, "draft note " + title);
    }
    async function wire(selector, prefix, action = "Connect") {
      await run(`
        document.querySelector('${selector} .source').click();
        const choices = [...document.querySelectorAll("#wire-menu[open] section button")];
        const match = choices.find(b => b.textContent.startsWith(${JSON.stringify(action + " · " + prefix)}));
        if (!match) throw Error(choices.slice(0, 8).map(b => b.textContent).join(", "));
        match.click();
      `);
    }
    const simple = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) { return vec4(0.25); }";
    const reset = new vscode.WorkspaceEdit();
    reset.replace(file.uri, new vscode.Range(file.positionAt(0), file.positionAt(original.length)), simple);
    await vscode.workspace.applyEdit(reset);
    await wait("!!document.querySelector('[data-label=\"vec4(0.25)\"]')", "simple destination");
    const place = async name => {
      await run(`
        if (document.querySelector("#palette").hidden) document.querySelector("#show-palette").click();
        document.querySelector("[aria-label='Add ${name} at center']").click();
      `);
      await wait(`!!document.querySelector('.draft[data-label="${name}"]')`, "place " + name);
    };
    await place("Float Constant");
    await annotate(".draft", "Scale factor", "Use the bridge");
    const preview = async () => {
      await wire(".draft", "Fragment Output", "Scale");
      await wait("!!document.querySelector('#wire-menu[open] pre')", "review annotated bridge");
    };
    await preview();
    await click("#wire-menu > button:first-of-type");
    assert.equal(file.getText(), simple);
    assert.equal(await run("return document.querySelector('.draft .node-note').title"), "Use the bridge");
    assert.deepEqual(JSON.parse(await fs.readFile(layout, "utf8")), afterRename);
    await preview();
    await click("#wire-menu > button:last-of-type");
    await wait("document.querySelector('.node:not(.draft) .node-note')?.title === 'Use the bridge'", "bridge keeps note");
    assert.equal(file.getText(), simple.replace("vec4(0.25)", "((vec4(0.25)) * 0.0)"));
    await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => file.getText() === simple, "undo annotated bridge");
    await wait("!document.querySelector('.node-note')", "bridge note disappears on undo");
    await place("Float Constant");
    await annotate(".draft", "Angle input", "In radians");
    await place("Sine");
    await annotate(".draft[data-label=Sine]", "Wave height", "Ripple strength");
    await edit(".inspect-rename input", "waveHeight");
    await click(".inspect-rename button");
    await wait("document.querySelector('.draft[data-label=Sine] .result-field')?.value === 'waveHeight'", "name draft");
    await wire(".draft[data-label=\"Float Constant\"]", "Sine · draft-");
    await wait("!!document.querySelector('.draft .unlink')", "annotated input connected");
    assert.equal(file.getText(), simple);
    await wire(".draft[data-label=Sine]", "Vector 4 · L1");
    const expected = simple.replace("return vec4(0.25)", "float waveHeight = sin(0.0); return vec4(waveHeight)");
    await waitFor(() => file.getText() === expected, "ordinary GLSL with no annotations");
    const hasNotes = `["Wave height", "Angle input"].every((title, i) =>
      [...document.querySelectorAll(".node:not(.draft) strong")].some(el => el.textContent === title
        && el.querySelector(".node-note")?.title === ["Ripple strength", "In radians"][i]))`;
    await wait(hasNotes, "both details on authored nodes");
    const clipboard = vscode.env.clipboard;
    const previous = await clipboard.readText();
    const selectedDraft = ".draft[aria-pressed=true]";
    const copiedNote = `document.querySelector('${selectedDraft} strong')?.textContent === "Wave height"
      && document.querySelector('${selectedDraft} .node-note')?.title === "Ripple strength"`;
    const beforeCopy = await fs.readFile(layout, "utf8");
    let fragment;
    try {
      await run("document.querySelector('[data-builtin=Sine]').click()");
      await shortcut("c");
      await wait("document.querySelector('#toast-text').textContent === 'Graph selection copied'", "copy named Sine");
      fragment = await clipboard.readText();
      assert.deepEqual(JSON.parse(fragment).cards[0].annotation, { label: "Wave height", description: "Ripple strength" });
      await shortcut("v");
      await wait(copiedNote, "paste authored note onto a draft");
      await shortcut("d");
      await wait(`document.querySelectorAll(".draft").length === 2 && ${copiedNote}`, "duplicate pasted note");
      await annotate(selectedDraft, "Echo", "Only the duplicate");
      await wait(`document.querySelector('.draft[aria-pressed=false] .node-note')?.title === 'Ripple strength'
        && document.querySelector('${selectedDraft} strong')?.textContent === 'Echo' && ${hasNotes}`, "independent details");
      assert.equal(await clipboard.readText(), fragment);
      assert.equal(file.getText(), expected);
      assert.equal(await fs.readFile(layout, "utf8"), beforeCopy);
      for (const remaining of [1, 0]) {
        await run(`document.querySelector('.draft [aria-label="Discard draft"]').click()`);
        await wait(`document.querySelectorAll('.draft').length === ${remaining}`, "discard copy");
      }
      console.log("SHADER_COPY_NOTES passed source copy, paste, draft duplicate and independent edits");
    } finally {
      if (fragment && await clipboard.readText() === fragment) await clipboard.writeText(previous);
    }
    if (process.env.TUA_TEST_SHADER_SCREENSHOT) {
      if (await run("return !document.querySelector('#palette').hidden")) await click("#close-palette");
      await click("#fit");
      await frames();
      await run("document.querySelector('[data-builtin=Sine] .node-note').click()");
      await frames();
      await captureEvidence(file);
    }
    await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => file.getText() === simple, "undo annotated connection in one step");
    await wait("!document.querySelector('.node-note')", "notes do not leak onto old operands");
    await vscode.commands.executeCommand("redo");
    await wait(hasNotes, "redo restores both notes");
    await vscode.commands.executeCommand("undo");
    await waitFor(() => file.getText() === simple, "undo connection before restoring fixture");
    await undo();
    console.log("SHADER_DRAFT_NOTES passed nested draft labels, descriptions, exact GLSL, undo and redo");
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    await openReference(reference, "wave.glsl");
    const current = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
    await vscode.commands.executeCommand("vscode.openWith", current.uri, "tua.shaderGraph", vscode.ViewColumn.Three);
    const splits = await graphViews("vec2(0.5, 0.39)", 2);
    try {
      for (const split of splits) {
        await waitFor(() => split.evaluate("!!document.querySelector('.node-note')"), "note restored on reopen");
      }
      await splits[0].evaluate(`(() => {
        document.querySelector(".node-note").click();
        const group = document.querySelector(".inspect-notes");
        group.querySelector("input").value = "";
        group.querySelector("textarea").value = "";
        group.querySelector("textarea").dispatchEvent(new Event("input", { bubbles: true }));
        group.querySelector("button").click();
      })()`);
      for (const split of splits) {
        await waitFor(() => split.evaluate("!document.querySelector('.node-note')"), "clear in both splits");
      }
      assert.deepEqual(Object.values(JSON.parse(await fs.readFile(layout, "utf8")).annotations)
        .map(note => note.label).sort(), [
          ...Object.values(afterRename.annotations).filter(note => note.label !== label).map(note => note.label),
          "Angle input", "Scale factor", "Wave height",
        ].sort());
      assert.equal(current.isDirty, false);
      console.log("SHADER_NOTES_SPLITS passed reopen and clearing from a split");
      const reopen = new vscode.WorkspaceEdit();
      reopen.replace(current.uri, new vscode.Range(current.positionAt(0), current.positionAt(original.length)), expected);
      await vscode.workspace.applyEdit(reopen);
      for (const split of splits) {
        await waitFor(() => split.evaluate(hasNotes), "both draft notes restored from shared layout");
      }
      assert(await current.save());
      assert.equal(await fs.readFile(fixtures.shaderGraphWave, "utf8"), expected);
    } finally {
      for (const split of splits) split.browser.dispose();
    }
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
    const [reopened] = await graphViews("sin(0.0)");
    try {
      await waitFor(() => reopened.evaluate(hasNotes), "both draft notes reopened on saved shader");
      console.log("SHADER_DRAFT_NOTES passed cancel and confirm bridge, split views, save and reopen");
      const shader = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
      await exerciseExtraction(reopened, shader, layout, hasNotes);
    } finally {
      reopened.browser.dispose();
    }
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
    const [extracted] = await graphViews("signalA(x)");
    let independent;
    try {
      await waitFor(() => extracted.evaluate(hasNotes), "reopen saved helper with both notes");
      console.log("SHADER_EXTRACT_NOTES passed palette, preview, multiple results, undo, redo and saved helper");
      independent = await exerciseDetach(extracted, await vscode.workspace.openTextDocument(fixtures.shaderGraphWave), layout);
    } finally {
      extracted.browser.dispose();
    }
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
    const [detached] = await graphViews("tuaPrivate1(x)");
    try {
      await waitFor(() => detached.evaluate(independent), "reopen with independent private notes");
      console.log("SHADER_DETACH_NOTES passed call, helper tree, independent edits, undo, redo and reopen");
    } finally {
      detached.browser.dispose();
    }
  } catch (error) {
    console.log("SHADER_NOTES_FAILURE", await run(`
      return [document.activeElement.outerHTML.slice(0, 96), document.querySelector("#status").textContent,
        document.querySelector("#inspector-body").innerText.slice(0, 250),
        document.querySelector(".node[aria-pressed=true]")?.innerText];
    `).catch(() => "graph closed"));
    throw error;
  } finally {
    browser.dispose();
    view.browser.dispose();
  }
};

function helperTools(view, shader) {
  const run = code => view.evaluate("(() => {" + code + "})()");
  const wait = (condition, title) => waitFor(() => view.evaluate(condition), title).catch(async error => {
    console.log("SHADER_HELPER_FAILURE", await run(`return [document.querySelector("#status").textContent,
      document.querySelector("#subgraph-editor").innerText, document.querySelector("#subgraph-path").innerText,
      [...document.querySelectorAll(".node")].map(n => [n.dataset.label, n.querySelector(".node-note")?.title])]`));
    throw error;
  });
  const history = async command => {
    await vscode.window.showTextDocument(shader, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand(command);
  };
  const annotate = async (text, title, description) => {
    await run(`
      document.querySelector('[data-label="${text}"]').click();
      if (document.querySelector("#inspector").hidden) document.querySelector("#details").click();
      const group = document.querySelector(".inspect-notes");
      group.querySelector("input").value = ${JSON.stringify(title)};
      group.querySelector("textarea").value = ${JSON.stringify(description)};
      group.querySelector("textarea").dispatchEvent(new Event("input", { bubbles: true }));
      group.querySelector("button").click();
    `);
    await wait(`document.querySelector('[data-label="${text}"] .node-note')?.title === ${JSON.stringify(description)}`,
      "annotate " + text);
  };
  const action = name => run(`[...document.querySelectorAll("#subgraph-editor button")]
    .find(b => b.textContent === ${JSON.stringify(name)}).click()`);
  return { run, wait, history, annotate, action };
}

async function exerciseExtraction(view, shader, layout, hasNotes) {
  const { run, wait, history, annotate, action } = helperTools(view, shader);
  const original = shader.getText();
  // The single-input palette command applies to return expressions.
  const replaceShader = async text => {
    const edit = new vscode.WorkspaceEdit();
    edit.replace(shader.uri, new vscode.Range(shader.positionAt(0), shader.positionAt(shader.getText().length)), text);
    assert(await vscode.workspace.applyEdit(edit));
  };
  await replaceShader(original.replace("float waveHeight = sin(0.0); return vec4(waveHeight)", "return vec4(0.02 * 1.0)"));
  await wait(`!!document.querySelector('[data-label="0.02 * 1.0"]')`, "palette extraction fixture");
  await annotate("0.02", "Angle input", "In radians");
  await annotate("0.02 * 1.0", "Wave height", "Ripple strength");
  await run(`
    if (document.querySelector("#palette").hidden) document.querySelector("#show-palette").click();
    document.querySelector("[data-item=extract]").click();
    document.querySelector("#extract input").value = "tuaSignal";
    document.querySelector("#extract button[value=create]").click();
  `);
  await waitFor(() => shader.getText().includes("return value * 1.0;"), "extract scalar operation");
  await wait(`document.querySelector('[data-family="Subgraph input"] .node-note')?.title === "In radians"
    && document.querySelector('[data-label="value * 1.0"] .node-note')?.title === "Ripple strength"
    && ${hasNotes}`, "palette helper input and Multiply retain their own notes");
  await history("undo");
  await wait(`!!document.querySelector('[data-label="0.02 * 1.0"]') && ${hasNotes}`, "undo scalar extraction");

  await replaceShader(await fs.readFile(path.resolve(__dirname, "../../../../../examples/features/src/assets/subgraphs.glsl"), "utf8"));
  await wait(`!!document.querySelector('[data-label="signalA(x)"]')`, "two-result extraction fixture");
  const before = shader.getText();
  await annotate("signalA(x)", "Wave height", "Ripple strength");
  await annotate("cos(y)", "Angle input", "In radians");
  const saved = await fs.readFile(layout, "utf8");
  await run(`
    document.querySelector('[data-label="signalA(x)"]').click();
    document.querySelector('[data-label="cos(y)"]').dispatchEvent(new MouseEvent("click", { bubbles: true, shiftKey: true }));
  `);
  await wait("document.querySelector('#selection-count').textContent === '2 selected'", "select both labeled calls");
  await run(`
    document.querySelector("#edit-selection").click();
    document.querySelector('[data-key="extract"]').click();
    document.querySelector('#subgraph-editor [aria-label="Function name"]').value = "waveSignal";
  `);
  await action("Preview");
  await wait(`document.querySelector("#subgraph-editor pre:last-of-type")?.textContent.includes("float waveSignal(")`,
    "preview selected initializers");
  assert.equal(shader.getText(), before);
  assert.equal(await fs.readFile(layout, "utf8"), saved);
  await action("Apply to GLSL");
  await waitFor(() => shader.getText().includes("float waveSignal("), "extract selection");
  const after = shader.getText();
  const paired = `document.querySelector('[data-label="signalA(x)"] .node-note')?.title === "Ripple strength"
    && document.querySelector('[data-label="cos(y)"] .node-note')?.title === "In radians" && ${hasNotes}`;
  const inside = `document.querySelector('[data-label="waveSignal(x, y, b)"]')
    && !document.querySelector('[data-label="waveSignal(x, y, b)"] .node-note') && ${paired}`;
  await wait(inside, "notes on moved nodes only");
  assert(!after.includes("Ripple strength") && !after.includes("Angle input"));
  await run(`document.querySelector('[data-label="waveSignal(x, y, b)"] .drill').click()`);
  await wait(`document.querySelector("#subgraph-path strong")?.textContent === "waveSignal" && ${hasNotes}`,
    "both notes in focused helper");
  await history("undo");
  await waitFor(() => shader.getText() === before, "undo selection extraction");
  // The focused helper already has both labels. Wait for the original
  // function list as well, so redo cannot race the undo snapshot.
  await wait(`![...document.querySelectorAll("#scope option")].some(o => o.text.startsWith("waveSignal"))
    && ${paired}`, "undo shows original notes");
  await history("redo");
  await waitFor(() => shader.getText() === after, "redo selection extraction");
  await wait(inside, "redo shows notes in helper only");
  assert(await shader.save());
}

async function exerciseInterface(view, shader, layout, first, second) {
  const { run, wait, history, annotate, action } = helperTools(view, shader);
  const before = shader.getText();
  const back = () => run('document.querySelector("#subgraph-path button").click()');
  await run(`document.querySelector('[data-label="${first}"] .drill').click()`);
  await wait(`document.querySelector("#subgraph-path strong")?.textContent === "waveSignal"`, "focus linked helper");
  await annotate("float x", "Phase input", "Drive the first wave");
  await back();
  await wait(`!!document.querySelector('[data-label="${second}"]')`, "return to linked calls");
  const saved = await fs.readFile(layout, "utf8");
  await run(`
    document.querySelector('[data-label="${second}"]').click();
    if (document.querySelector("#inspector").hidden) document.querySelector("#details").click();
    [...document.querySelectorAll("#inspector-body button")].find(b => b.textContent === "Edit interface").click();
    const field = name => document.querySelector('#subgraph-editor [aria-label="' + name + '"]');
    field("Function name").value = "surfaceWave";
    field("Name of x").value = "phase";
    field("Role of x").value = "control";
    field("Role of x").dispatchEvent(new Event("change"));
    field("Default for x").value = "0.75";
    field("Name of tuaOut1").value = "reflected";
  `);
  await action("Preview");
  await wait(`document.querySelector("#subgraph-editor pre:last-of-type")?.textContent.includes("surfaceWave(")`,
    "preview interface");
  assert.equal(shader.getText(), before);
  assert.equal(await fs.readFile(layout, "utf8"), saved);
  await action("Apply to GLSL");
  const note = (text, title, description) => `document.querySelector('[data-label="${text}"] strong')?.textContent === "${title}"
    && document.querySelector('[data-label="${text}"] .node-note')?.title === "${description}"`;
  await wait(`document.querySelector("#subgraph-path strong")?.textContent === "surfaceWave"
    && ${note("signalA(phase)", "Wave height", "Ripple strength")}
    && document.querySelector('[data-family="Subgraph input"] .node-note')?.title === "Drive the first wave"`,
    "renamed input and nested expression retain notes");
  const after = shader.getText();
  assert(after.includes("float /*tua:control=0.75*/ phase") && after.includes("out float reflected"));
  assert(!after.includes("Phase input") && !after.includes("Ripple strength"));
  await back();
  const callers = name => `${note(first.replace("waveSignal", name), "Backdrop", "Keep linked")}
    && ${note(second.replace("waveSignal", name), "Reflection", "Only this call")}`;
  await wait(callers("surfaceWave"), "distinct notes after renaming both linked calls");
  for (const command of ["undo", "redo", "undo"]) {
    await history(command);
    const restored = command === "undo";
    await waitFor(() => shader.getText() === (restored ? before : after), command + " interface");
    await wait(callers(restored ? "waveSignal" : "surfaceWave"), command + " both instance notes");
  }
  console.log("SHADER_INTERFACE_NOTES passed port, control, helper body, linked calls, preview, undo and redo");
}

async function exerciseDetach(view, shader, layout) {
  const { run, wait, history, annotate, action } = helperTools(view, shader);
  const first = "waveSignal(x, y, b)";
  const second = "waveSignal(x, y, tuaOutput1)";
  const detached = "privateWave(x, y, tuaOutput1)";
  const inspect = name => run(`[...document.querySelectorAll("#inspector-body button")]
    .find(b => b.textContent === ${JSON.stringify(name)}).click()`);
  const preview = async call => {
    await action("Preview");
    await wait(`document.querySelector("#subgraph-editor pre:last-of-type")?.textContent.includes(${JSON.stringify(call)})`,
      "preview " + call);
  };
  await annotate("sin(v + time)", "Pulse", "Shared timing");
  await annotate(first, "Backdrop", "Keep linked");
  await inspect("Add linked instance");
  await preview(second);
  await action("Apply to GLSL");
  await wait(`!!document.querySelector('[data-label="${second}"]')`, "linked instance");
  assert.equal(await run(`return document.querySelector('[data-label="${second}"] .node-note')?.title ?? ""`), "");
  await annotate(second, "Reflection", "Only this call");
  await exerciseInterface(view, shader, layout, first, second);
  await run(`document.querySelector('[data-label="${second}"]').click();
    if (document.querySelector("#inspector").hidden) document.querySelector("#details").click();`);
  const before = shader.getText();
  const saved = await fs.readFile(layout, "utf8");
  await inspect("Detach instance");
  await run(`document.querySelector('#subgraph-editor [aria-label="Function name"]').value = "privateWave"`);
  await preview(detached);
  assert.equal(shader.getText(), before);
  assert.equal(await fs.readFile(layout, "utf8"), saved);
  await action("Apply to GLSL");
  const note = (text, title, description) => `document.querySelector('[data-label="${text}"] strong')?.textContent === "${title}"
    && document.querySelector('[data-label="${text}"] .node-note')?.title === "${description}"`;
  const shared = `${note(first, "Backdrop", "Keep linked")} && ${note("signalA(x)", "Wave height", "Ripple strength")}`;
  const copies = `${shared} && ${note(detached, "Reflection", "Only this call")}
    && [...document.querySelectorAll('[data-label="sin(v + time)"] .node-note')].filter(n => n.title === "Shared timing").length === 2`;
  await wait(`${copies} && ${note("tuaPrivate1(x)", "Wave height", "Ripple strength")}`, "copied helper and nested dependency");
  const after = shader.getText();
  assert(after.includes(detached) && !after.includes("Reflection"));
  await annotate("tuaPrivate1(x)", "Private height", "Reflection only");
  const independent = `${copies} && ${note("tuaPrivate1(x)", "Private height", "Reflection only")}`;
  await wait(independent, "private edit leaves originals untouched");
  assert.equal(shader.getText(), after);
  await history("undo");
  await waitFor(() => shader.getText() === before, "undo detach in one step");
  await wait(`${shared} && ${note(second, "Reflection", "Only this call")}
    && !document.querySelector('[data-label="tuaPrivate1(x)"]')`, "original instances on undo");
  await history("redo");
  await waitFor(() => shader.getText() === after, "redo detach in one step");
  await wait(independent, "private edit survives redo");
  assert(await shader.save());
  return independent;
}
