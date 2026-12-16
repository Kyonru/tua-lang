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
    await wait("document.querySelector('#status').textContent.includes('unused')", "reject existing name");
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
    await run("document.querySelector('[data-uniform=amount]').click()");
    await wait("!!document.querySelector('.inspect-rename > button')", "rename binding offered");
    await click(".inspect-rename > button");
    await edit("#parameter-dialog input", "power");
    await click("#parameter-dialog .primary");
    await wait("document.querySelector('#parameter-dialog').innerText.includes('Shader:send')", "game-side warning");
    assert.equal(file.getText(), source);
    await click("#parameter-dialog .primary");
    await waitFor(() => file.getText() === source.replaceAll("amount", "power"), "confirm uniform rename");
    await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => file.getText() === source, "undo extern rename");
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
    assert.deepEqual(JSON.parse(await fs.readFile(layout, "utf8")), saved);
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
      await wait("document.querySelector('#status').textContent === 'Graph selection copied'", "copy named Sine");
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
        .map(note => note.label).sort(), ["Angle input", "Scale factor", "Wave height"]);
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
    } finally {
      reopened.browser.dispose();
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
