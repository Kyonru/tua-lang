"use strict";

const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs/promises");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const { pointerTools } = require("./shader-wiring");

module.exports = async function stages(fixtures, { openReference, graphViews, replace }) {
  const source = [
    "// 🌊 Stage links",
    "varying vec2 flow;",
    "vec4 position(mat4 m, vec4 pos)",
    "{",
    "    flow = pos.xy;",
    "    return m * pos;",
    "}",
    "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
    "{",
    "    float wave = sin(uv.x);",
    "    return vec4(flow, wave, VaryingColor.a);",
    "}",
  ].join("\r\n");
  const file = fixtures.shaderGraphWave;
  await fs.writeFile(file, source);
  const doc = await vscode.workspace.openTextDocument(file);
  await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  const [view] = await graphViews("sin(uv.x)");
  const { run, frames, browser, screenshot, mouse, drag } = await pointerTools(view);
  const has = selector => run("return !!document.querySelector(" + JSON.stringify(selector) + ")");
  const click = async selector => {
    await run("document.querySelector(" + JSON.stringify(selector) + ").click()");
    await frames();
  };
  try {
    if (await has("#inspector[hidden]")) await click("#details");
    await click("#controls-tab");
    await waitFor(() => has("[data-varying=flow] [data-site=writes]"), "list a vertex write");
    assert.match(await run('return document.querySelector("[data-varying=VaryingColor]").textContent'), /Provided by LÖVE/);
    const renamed = source.replaceAll("flow", "waterUV");
    await replace(doc, source, renamed);
    await waitFor(() => has("[data-varying=waterUV] [data-site=reads]"), "unsaved renamed varying");
    assert(!await has("[data-varying=flow]"));
    for (const [key, line] of [["reads", 10], ["writes", 4], ["declarations", 1]]) {
      await click("[data-varying=waterUV] [data-site=" + key + "]");
      await waitFor(() => {
        const editor = vscode.window.activeTextEditor;
        return editor?.document === doc && editor.selection.start.line === line
          && doc.getText(editor.selection) === "waterUV";
      }, "select exact " + key + " token after rename");
      await vscode.commands.executeCommand("tua.openShaderGraph");
      await waitFor(() => has("[data-varying=waterUV] [data-site=" + key + "][aria-current]"), "reverse navigation from " + key);
    }
    const graphTabs = vscode.window.tabGroups.all.flatMap(group => group.tabs)
      .filter(tab => tab.input?.viewType === "tua.shaderGraph" && tab.input.uri.toString() === doc.uri.toString());
    assert.equal(graphTabs.length, 1, "return to the original graph without opening extra splits");
    await screenshot("varyings");
    const branches = renamed.replace("varying vec2 waterUV;",
      "#ifdef FIRST\r\nvarying vec2 waterUV;\r\n#else\r\nvarying float waterUV;\r\n#endif");
    await replace(doc, renamed, branches);
    await waitFor(() => has("[data-varying=waterUV] .varying-warning"), "conditional declarations");
    assert.equal(await run('return document.querySelectorAll("[data-varying=waterUV] [data-site=declarations]").length'), 2);
    assert.equal(doc.getText(), branches);
    assert.equal(await fs.readFile(file, "utf8"), source);
    console.log("SHADER_VARYINGS passed exact unsaved navigation, renamed sites, engine inputs and conditional declarations");

    const sample = (await fs.readFile(path.resolve(__dirname,
      "../../../../../examples/features/src/assets/stage-link.glsl"), "utf8")).replace(/\r?\n/g, "\r\n");
    const missing = sample.replace("return transform", "if (pos.x > 0.0) return transform");
    await replace(doc, branches, missing);
    const reason = "[data-group=varyings] .varying-warning";
    const pass = "[data-pass-value]";
    const modal = "#parameter-dialog[open]";
    const preview = modal + " button.primary";
    await waitFor(async () => await has(reason)
      && (await run('return document.querySelector("[data-group=varyings] .varying-warning").textContent')).includes("every vertex path"),
    "explain a missing vertex write");
    assert(!await has(pass));
    const assertSplits = text => {
      const split = vscode.window.visibleTextEditors.find(editor => editor.document === doc);
      assert(split, "visible GLSL split");
      for (const editor of vscode.window.visibleTextEditors) {
        if (editor.document === doc) assert.equal(editor.document.getText(), text);
      }
      assert.equal(doc.getText(), text);
    };
    assertSplits(missing);
    await replace(doc, missing, sample);
    await waitFor(() => has(pass), "pass value action");
    await waitFor(() => has('[data-boundary="vertex"]'), "guarded vertex output");
    assert(await has('[data-boundary="pixel"]'));
    assert(!await has('[data-kind="preproc_ifdef"]'));
    await click("#syntax");
    await waitFor(() => has('[data-kind="preproc_ifdef"]'), "original guards in syntax view");
    await click("#syntax");
    const field = value => run(`return [...document.querySelectorAll(".node input.scalar")].some(e => e.value === "${value}")`);
    for (const [oldValue, newValue] of [["0.73", "0.62"], ["0.25", "0.31"]]) {
      await waitFor(() => field(oldValue), "typed input " + oldValue);
      await run(`const el = [...document.querySelectorAll(".node input.scalar")].find(e => e.value === "${oldValue}");
        el.focus();
        el.value = "${newValue}";
        el.dispatchEvent(new KeyboardEvent("keydown", {key: "Enter", bubbles: true}));`);
      await waitFor(async () => doc.getText() === sample.replace(oldValue, newValue) && await field(newValue), "exact guarded change");
      await require("./shader-history")(doc, "undo", { browser, mouse, frames, run });
      assertSplits(sample);
    }
    const region = stage => '.stage-region[data-stage="' + stage + '"]';
    await waitFor(() => has(region("pixel")), "pixel stage region");
    assert(await has(region("vertex")));
    const frame = stage => run(`const r = document.querySelector('${region(stage)}').getBoundingClientRect();
      return [r.top, r.bottom]`);
    const pixel = await frame("pixel");
    assert((await frame("vertex"))[1] < pixel[0]);
    await click('[aria-label="Collapse Vertex"]');
    await waitFor(async () => !await has('.node[data-stage="vertex"]'), "hide vertex cards");
    assert(await has('.node[data-stage="pixel"]'));
    assert.deepEqual(await frame("pixel"), pixel);
    await click('[aria-label="Expand Vertex"]');
    await click('[aria-label="Focus Pixel"]');
    await waitFor(() => has('[aria-label="Show both stages"]'), "focus pixel");
    assert(!await has(region("vertex")));
    await click('[aria-label="Show both stages"]');
    await waitFor(() => has(region("vertex")), "restore both stages");
    await click('[aria-label="Focus Vertex"]');
    await waitFor(async () => !await has(region("pixel")), "focus vertex");
    await click('[aria-label="Show both stages"]');
    await waitFor(() => has(region("pixel")), "restore pixel");
    assertSplits(sample);
    await screenshot("stage-regions");
    console.log("SHADER_STAGE_REGIONS passed separate layouts, collapse and focus without edits");
    console.log("SHADER_STAGE_GUARDS passed both guarded inline edits, syntax and exact undo");
    if (await has("#controls-body[hidden]")) await click("#controls-tab");
    await waitFor(() => has(pass), "controls after inline edit");
    await click(pass);
    const setName = name => run('document.querySelector("#parameter-dialog input").value = ' + JSON.stringify(name));
    await setName("gradient");
    const before = doc.version;
    await click(preview);
    await waitFor(() => run('return !!document.querySelector(".parameter-error")?.textContent'), "reject a name collision");
    assert.equal(doc.version, before);
    assertSplits(sample);
    await setName("meshUV");
    await click(preview);
    const reviewed = () => has(modal + " pre");
    await waitFor(reviewed, "preview all stage edits");
    assert.deepEqual(await run('return [...document.querySelectorAll("#parameter-dialog pre")].map(el => el.textContent)'),
      ["varying vec2 meshUV;", "meshUV = gradient;", "uv → meshUV"]);
    assertSplits(sample);
    await run('document.getAnimations().forEach(animation => animation.finish())');
    await screenshot("pass-value");
    const changed = sample.replace("0.25", "0.250");
    await replace(doc, sample, changed);
    await waitFor(async () => !await has(modal) && await has(pass) && !await has("#controls-body[inert]"), "invalidate stale preview");
    assertSplits(changed);
    await click(pass);
    await run(`const select = document.querySelector('[aria-label="Vertex value"]');
      select.value = "height";
      select.dispatchEvent(new Event("change"));`);
    assert.match(await run(`return document.querySelector('[aria-label="Pixel input"]').value &&
      document.querySelector('[aria-label="Pixel input"]').selectedOptions[0].text`), /blue = 0.250/);
    await run(`const select = document.querySelector('[aria-label="Vertex value"]');
      select.value = "gradient";
      select.dispatchEvent(new Event("change"));`);
    await click(preview);
    await waitFor(reviewed, "fresh patch");
    await click(preview);
    const expected = changed.replace("#ifdef VERTEX", "varying vec2 meshUV;\r\n#ifdef VERTEX")
      .replace("return transform", "meshUV = gradient;\r\n    return transform").replace("band = uv", "band = meshUV");
    const linked = "[data-varying=meshUV] [data-site=reads]";
    await waitFor(() => has(linked), "show the new pixel read");
    assertSplits(expected);
    const love = process.env.TUA_LOVE_BIN || process.env.TUA_TEST_SHADER_LOVE;
    if (love) require("../../shader-stages-love")(changed, doc.getText(), love);
    for (const [command, text] of [["undo", changed], ["redo", expected]]) {
      await require("./shader-history")(doc, command, { browser, mouse, frames, run });
      await waitFor(async () => doc.getText() === text && await has(linked) === (command === "redo"), command + " stage link");
      assertSplits(text);
    }
    assert.equal(await fs.readFile(file, "utf8"), source);
    console.log("SHADER_STAGE_LINK passed refusal, preview, stale edits, exact dirty source and single undo/redo");

    const history = command => require("./shader-history")(doc, command, { browser, mouse, frames, run });
    await history("undo");
    assertSplits(changed);
    if (!await has("#inspector[hidden]")) await click("#details");
    if (!await has("#palette[hidden]")) await click("#show-palette");
    const gradient = '.node[data-kind="binary_expression"][data-label*=" + vec2("] .source[data-handleid="out"]';
    const band = '.node[data-label="vec2 band = uv;"] .target[data-input="uv"]';
    const blue = '.target[data-input="0.250"]';
    const wire = ".react-flow__edge.stage-wire";
    await waitFor(async () => await has(gradient) && await has(band), "typed vertex and pixel handles");
    await click("#fit");
    await frames();
    const stages = async () => [await frame("vertex"), await frame("pixel")];
    const placement = await stages();
    await screenshot("before-drag");
    await drag(gradient, blue, false, async () => {
      assert(!await has(blue + ".compatible"));
      assert(await has(band + ".compatible"));
    });
    assert(!await has(modal));
    assertSplits(changed);
    const y = gradient.replace('="out"', '="y"');
    await drag(y, blue);
    await waitFor(reviewed, "preview a scalar component wire");
    assert.deepEqual(await run('return [...document.querySelectorAll("#parameter-dialog pre")].map(el => el.textContent)'),
      ["varying float meshValue;", "meshValue = gradient.y;", "0.250 → meshValue"]);
    const edit = modal + " .controls button:nth-child(2)";
    await click(edit);
    await setName("meshHeight");
    await click(preview);
    await waitFor(reviewed, "review edited name");
    await click(edit);
    assert.equal(await run('return document.querySelector("#parameter-dialog input").value'), "meshHeight");
    await click(modal + " .controls button:first-child");
    assertSplits(changed);
    await drag(gradient, band);
    await waitFor(reviewed, "preview a direct stage wire");
    assert.deepEqual(await run('return [...document.querySelectorAll("#parameter-dialog pre")].map(el => el.textContent)'),
      ["varying vec2 meshUV;", "meshUV = gradient;", "uv → meshUV"]);
    assertSplits(changed);
    await click(modal + " .controls button:first-child");
    assert(!await has(modal));
    assertSplits(changed);
    await drag(gradient, band);
    await waitFor(reviewed, "preview again after cancel");
    await click(preview);
    await waitFor(async () => doc.getText() === expected && await has(wire), "draw the interpolated wire");
    assertSplits(expected);
    assert.match(await run('return document.querySelector(".stage-wire").textContent'), /meshUV/);
    assert.deepEqual(await stages(), placement, "keep both regions in place on drop");
    await screenshot("stage-wire");
    if (love) require("../../shader-stages-love")(changed, doc.getText(), love);
    await history("undo");
    await waitFor(async () => !await has(wire) && await has(band), "remove stage wire on undo");
    assertSplits(changed);
    await history("redo");
    await waitFor(() => has(wire), "derive stage wire again on redo");
    assertSplits(expected);
    assert.equal(await fs.readFile(file, "utf8"), source);
    console.log("SHADER_STAGE_WIRE passed typed pointer drag, cancel, preview, apply and one undo/redo");

    await require("./shader-stage-authoring")({ doc, run, has, click, frames, browser, drag, history, replace,
      assertSplits, screenshot, setName, expected, love });

    // A stage block can hold helpers and externs. They connect in that stage
    // and are never offered in the other one.
    const guarded = ("#ifdef VERTEX // sway\nextern number sway;\nfloat lean(float x)\n{\n    return x * 2.0;\n}\n\n"
      + "vec4 position(mat4 transform, vec4 pos)\n{\n    float push = lean(0.125);\n    pos.x = pos.x + push;\n    pos.y = pos.y + sway;\n    return transform * pos;\n}\n#endif\n\n"
      + "#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float shade = uv.y * 0.375;\n    return vec4(shade, uv, 1.0) * color;\n}\n#endif\n").replace(/\n/g, doc.eol === vscode.EndOfLine.CRLF ? "\r\n" : "\n");
    await replace(doc, doc.getText(), guarded);
    const sway = '.node[data-uniform="sway"] .source';
    const own = '.target[data-input="0.125"]', other = '.target[data-input="0.375"]';
    await waitFor(async () => await has(sway) && await has(own + ".connectable") && await has(other + ".connectable"), "editable stage helpers and externs");
    await click("#fit");
    await frames();
    await drag(sway, other, false, async () => {
      assert(await has(own + ".compatible"), "the extern connects in its own stage");
      assert(!await has(other + ".compatible"), "the extern does not reach the other stage");
    });
    assertSplits(guarded);
    await drag(sway, own);
    await waitFor(() => doc.getText() === guarded.replace("lean(0.125)", "lean(sway)"), "connect an extern inside its stage block");
    await history("undo");
    await waitFor(() => doc.getText() === guarded, "undo the guarded connection");
    console.log("SHADER_STAGE_BLOCKS passed helpers and externs inside a stage block, kept out of the other stage, with one undo");

    // A number macro is a value like any other. It reaches every stage, and
    // Controls edits the number in its #define.
    const eol = doc.eol === vscode.EndOfLine.CRLF ? "\r\n" : "\n";
    const turns = ["#define STEPS 4", "#define PI 3.14159 // half a turn", "#ifdef VERTEX",
      "vec4 position(mat4 transform, vec4 pos)", "{", "    pos.x = pos.x + PI;", "    return transform * pos;", "}", "#endif",
      "vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)", "{", "    float steps = float(STEPS);", "    return vec4(uv, 0.375, steps);", "}", ""].join(eol);
    await replace(doc, doc.getText(), turns);
    const define = '.node[data-kind="preproc_def"]', pi = define + '[data-label^="#define PI"] .source', shade = '.target[data-input="0.375"]';
    await waitFor(async () => await has(pi) && await has(shade + ".connectable"), "editable wires beside number macros");
    assert.deepEqual(await run("return [...document.querySelectorAll(" + JSON.stringify(define + " strong") + ")].map(el => el.textContent)"), ["STEPS", "PI"]);
    assert.equal(await run("return document.querySelectorAll('.node[data-kind=preproc_arg]').length"), 0, "one card for each macro");
    await click("#fit");
    await frames();
    await screenshot("number-macros");
    await drag(pi, shade);
    await waitFor(() => doc.getText() === turns.replace("0.375", "PI"), "connect a number macro from its definition");
    await history("undo");
    await waitFor(() => doc.getText() === turns, "undo the macro connection in one step");
    await click("#controls-tab");
    const value = name => '[data-group="macros"] [data-parameter="' + name + '"] input';
    const commit = (name, text) => run("const el = document.querySelector(" + JSON.stringify(value(name)) + "); el.focus(); el.value = "
      + JSON.stringify(text) + "; el.dispatchEvent(new Event('change')); el.blur();");
    await waitFor(async () => await has(value("PI")) && await has(value("STEPS")), "number macros in Controls");
    await screenshot("number-macro-controls");
    await commit("PI", "3.0");
    const changed3 = turns.replace("3.14159", "3.0");
    await waitFor(() => doc.getText() === changed3, "edit a number macro's value");
    await waitFor(() => run("return document.querySelector(" + JSON.stringify(value("PI")) + ")?.value === '3.0'"), "show the new macro value");
    await commit("STEPS", "8");
    await waitFor(() => doc.getText() === changed3.replace("STEPS 4", "STEPS 8"), "keep a whole number whole");
    await history("undo");
    await history("undo");
    await waitFor(() => doc.getText() === turns, "undo both macro values");
    await click("#inspect-tab");
    console.log("SHADER_NUMBER_MACROS passed one card for each macro, a wire from its definition, its value in Controls, whole numbers and undo");

    // Other macros are cards too. A function macro takes wires only for the
    // inputs that it uses exactly once.
    const eased = ["#define MIDDLE vec2(0.5, 0.5)", "#define EASE(low, t) smoothstep(low, 1.0, t)", "#define SQUARE(v) ((v) * (v))",
      "vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)", "{", "    vec2 at = uv;",
      "    return vec4(at, EASE(0.125, 0.25), SQUARE(0.375));", "}", ""].join(eol);
    await replace(doc, doc.getText(), eased);
    const call = '.node[data-kind="function_call"]', ease = call + '[data-label^="EASE"]', square = call + '[data-label^="SQUARE"]';
    const middle = define + '[data-label^="#define MIDDLE"] .source', low = ease + ' .target[data-input="0.125"]';
    await waitFor(async () => await has(middle) && await has(low + ".connectable") && await has(square), "macro cards with inputs");
    assert.deepEqual(await run("return [...document.querySelectorAll(" + JSON.stringify(ease + " .port > span") + ")].map(el => el.textContent)"), ["low", "t"]);
    assert(!await has(square + " .target.connectable"), "an input that the macro repeats takes no wire");
    assert.match(await run("return document.querySelector(" + JSON.stringify(square + " .port > span") + ").title"), /does not use v exactly once/);
    await click("#fit");
    await frames();
    await screenshot("macro-cards");
    await drag(square + " .source", low);
    await waitFor(() => doc.getText().includes("EASE(tuaWire1, 0.25), tuaWire1)"), "connect one macro to another macro's input");
    await history("undo");
    await waitFor(() => doc.getText() === eased, "undo the macro input in one step");
    await drag(middle, '.target[data-input="uv"]');
    await waitFor(() => doc.getText() === eased.replace("at = uv", "at = MIDDLE"), "connect a vector macro from its definition");
    await history("undo");
    await waitFor(() => doc.getText() === eased, "undo the vector macro");
    console.log("SHADER_OTHER_MACROS passed vector and function macro cards, named inputs, an input used twice, two wires and undo");

    // Statements around and inside an #ifdef connect. Cards that the preview
    // leaves out say so, and follow the Preview tab's defines.
    const glowing = ["#ifdef GL_ES", "#define PRECISION mediump", "#else", "#define PRECISION", "#endif",
      "extern PRECISION number glow;", "vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)", "{",
      "    float shade = uv.x * 0.5;", "#ifdef GLOW", "    float extra = glow * 0.25;", "    shade = shade + extra;", "#endif",
      "    return vec4(uv, 0.375, shade);", "}", ""].join(eol);
    await replace(doc, doc.getText(), glowing);
    const rate = '.node[data-uniform="glow"] .source', inside = '.target[data-input="0.25"]', after = '.target[data-input="0.375"]';
    await waitFor(async () => await has(rate) && await has(inside + ".connectable") && await has(after + ".connectable"), "editable wires around and inside a condition");
    const offLines = () => run("return [...new Set([...document.querySelectorAll('.node[data-off]')].map(el => el.dataset.label))]");
    const marked = await offLines();
    assert.deepEqual([...marked].sort(), ["0.25", "extra", "float extra = glow * 0.25;", "glow * 0.25", "shade", "shade + extra", "shade = shade + extra"],
      "mark only the cards in the block");
    assert(!await run("return document.querySelector('.node[data-label=\"uv.x * 0.5\"]').hasAttribute('data-off')"), "statements around it stay");
    assert.match(await run("return document.querySelector('.node[data-off]').title"), /"#ifdef GLOW" on line 10 is off\. Change it in Preview/);
    await click("#fit");
    await frames();
    await screenshot("conditions");
    await drag(rate, after);
    await waitFor(() => doc.getText() === glowing.replace("0.375", "glow"), "connect after the block");
    await history("undo");
    await waitFor(() => doc.getText() === glowing, "undo the wire after the block");
    await drag(rate, inside);
    await waitFor(() => doc.getText() === glowing.replace("0.25", "glow"), "connect inside the block");
    await history("undo");
    await waitFor(() => doc.getText() === glowing, "undo the wire inside the block");
    await click("#preview-tab");
    await waitFor(() => has('[aria-label="Define GLOW"]'), "the GLOW define");
    await click('[aria-label="Define GLOW"]');
    await waitFor(async () => !(await offLines()).length, "cards return with their define");
    await click('[aria-label="Define GLOW"]');
    await waitFor(async () => (await offLines()).length === marked.length, "cards go out with their define");
    await click("#inspect-tab");
    console.log("SHADER_CONDITIONS passed precision macros, wires after and inside an #ifdef, undo, and cards that follow the preview's defines");

  } finally {
    browser.dispose();
    view.browser.dispose();
  }
};
