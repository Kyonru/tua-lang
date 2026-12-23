"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { BrowserSession, waitFor } = require("../../webview/cdp");
const textHistory = require("./text-history");
const palettePointer = require("./palette-pointer");

// Use the workbench's real hit testing and a multi-frame pointer drag. Synthetic
// clicks on the webview DOM miss covered handles and offscreen placements.
async function pointerTools(view) {
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const targets = await (await fetch("http://127.0.0.1:" + port + "/json/list")).json();
  const page = targets.find(t => t.type === "page" && t.url.includes("workbench"));
  const browser = await BrowserSession.connect(page.webSocketDebuggerUrl);
  // Keep both the workbench and its separate webview focused during
  // pointer input. Exercise focus loss explicitly at a known drop target.
  await browser.send("Emulation.setFocusEmulationEnabled", { enabled: true });
  await view.browser.send("Emulation.setFocusEmulationEnabled", { enabled: true });
  const run = code => view.evaluate("(() => {" + code + "})()");
  const wait = (condition, label) => waitFor(() => run("return " + condition), label);
  const frames = () => view.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r(true))))");
  const screenshot = async name => {
    if (!process.env.TUA_TEST_CONNECTIONS) return;
    const result = await browser.send("Page.captureScreenshot", { format: "png" });
    await fs.writeFile(process.env.TUA_TEST_CONNECTIONS + "-" + name + ".png", Buffer.from(result.data, "base64"));
  };
  let modifiers = 0;
  async function alt(held) {
    modifiers = held ? 1 : 0;
    // Deliver the stationary modifier change to the webview. The Linux
    // workbench can consume a synthetic Alt key-up in its menu bar before
    // it reaches the iframe. The drag and release still use native mouse
    // input with the corresponding modifier mask.
    await view.evaluate(`window.dispatchEvent(new KeyboardEvent(${JSON.stringify(held ? "keydown" : "keyup")}, {
      key: "Alt", code: "AltLeft", altKey: ${held}, bubbles: true,
    }))`);
    await frames();
  }
  async function feedback(title, detail) {
    const read = () => run(`
      const panel = document.querySelector(".wire-feedback");
      if (!panel) return null;
      const box = panel.getBoundingClientRect();
      const graph = document.querySelector("#graph").getBoundingClientRect();
      return {
        title: panel.querySelector("strong").textContent,
        detail: panel.querySelector("span").textContent,
        visible: box.width > 0 && box.height > 0 && box.left >= graph.left && box.right <= graph.right
          && box.top >= graph.top && box.bottom <= graph.bottom && getComputedStyle(panel).pointerEvents === "none",
      };
    `);
    let shown;
    await waitFor(async () => {
      shown = await read();
      return shown?.title === title;
    }, `wire feedback ${title}`);
    assert.equal(shown.title, title);
    assert(shown.visible && shown.detail.includes(detail), JSON.stringify(shown));
  }
  const mouse = (type, x, y, pressed) => browser.send("Input.dispatchMouseEvent", {
    type, x, y, modifiers, button: "left", buttons: pressed ? 1 : 0, clickCount: type === "mouseMoved" ? 0 : 1,
  });
  // Press at workbench coordinates. After focus moves to a text editor, the
  // workbench can drop the next pointer events before the webview gets them,
  // so nudge the pointer until a move arrives and only then press.
  async function press(x, y) {
    await run(`if (!window.tuaPointerMoves) {
      window.tuaPointerMoves = { count: 0 };
      window.addEventListener("pointermove", () => window.tuaPointerMoves.count++, true);
    }`);
    const moves = () => run("return window.tuaPointerMoves.count");
    const before = await moves();
    await waitFor(async () => {
      await mouse("mouseMoved", x + 1, y, false);
      await mouse("mouseMoved", x, y, false);
      await frames();
      return await moves() > before;
    }, "the webview to receive pointer events");
    await mouse("mousePressed", x, y, true);
  }
  // Wait for edits, fits and pans to finish, so a point read now stays right.
  async function still() {
    const view = () => run("return document.querySelector('.react-flow__viewport')?.style.transform");
    let last;
    await waitFor(async () => {
      const previous = last;
      last = await view();
      await frames();
      return previous === last && last === await view()
        && !await run("return document.querySelector('#status').textContent.includes('Updating')");
    }, "the canvas to stop moving");
  }
  async function hitPoint(selector, wire = false, segment) {
    const origin = await browser.evaluate(`(() => {
      const frame = [...document.querySelectorAll("iframe")].find(f => f.src.startsWith("vscode-webview:") && f.clientWidth);
      const rect = frame?.getBoundingClientRect();
      return rect && [rect.x, rect.y];
    })()`);
    const part = await run(`
      const element = document.querySelector(${JSON.stringify(selector)});
      if (!element) return;
      const b = element.getBoundingClientRect();
      if (element.matches(".react-flow__pane")) {
        for (const fx of [0.09, 0.58, 0.34, 0.76]) {
          for (const fy of [0.12, 0.5, 0.74, 0.32]) {
            const x = Math.round(b.left + b.width * fx);
            const y = Math.round(b.top + b.height * fy);
            if ([0, -6, 6].every(d => document.elementFromPoint(x + d, y + d) === element)) {
              return { x, y, ok: true };
            }
          }
        }
        return { ok: false, hit: "no blank canvas" };
      }
      const path = ${wire} && element.querySelector(".react-flow__edge-path");
      if (path) {
        // A long curve may cross a card or another wire. Only drop on a
        // visible segment. The preview paths are transparent to a moved tap.
        for (const fraction of [0.5, 0.35, 0.65, 0.2, 0.8, 0.1, 0.9]) {
          let length = path.getTotalLength() * fraction;
          const segment = ${JSON.stringify(segment)};
          if (segment) {
            const first = path.cloneNode();
            first.setAttribute("d", path.getAttribute("d").split(" C").slice(0, 2).join(" C"));
            const cut = first.getTotalLength();
            length = segment === 1 ? cut * fraction : cut + (path.getTotalLength() - cut) * fraction;
          }
          const p = path.getPointAtLength(length).matrixTransform(path.getScreenCTM());
          const x = Math.round(p.x), y = Math.round(p.y);
          const hit = document.elementsFromPoint(x, y).find(el => !el.closest(".preview-out, .preview-wire"));
          if (element.contains(hit)) return { x, y, ok: true };
        }
        return { ok: false, hit: "no exposed segment" };
      }
      const x = b.x + b.width / 2, y = b.y + b.height / 2;
      const hit = document.elementFromPoint(x, y);
      return { x, y, ok: element.contains(hit), hit: hit?.outerHTML.slice(0, 120) };
    `);
    return { origin, part };
  }
  async function point(selector, wire = false, segment) {
    let hit;
    await waitFor(async () => {
      hit = await hitPoint(selector, wire, segment);
      return hit.origin && hit.part?.ok;
    }, `visible pointer target ${selector}`).catch(error => {
      throw new Error(`${error.message}: ${JSON.stringify(hit)}`);
    });
    return [hit.origin[0] + hit.part.x, hit.origin[1] + hit.part.y];
  }
  const click = async (selector, wire = false) => {
    const p = await point(selector, wire);
    await press(...p);
    await mouse("mouseReleased", ...p, false);
    await frames();
  };
  const drag = async (from, to, wire = false, interrupt) => {
    await still();
    const [x, y] = await point(from);
    const [endX, endY] = await point(to, wire);
    await press(x, y);
    for (let i = 1; i <= 12; i++) {
      await mouse("mouseMoved", x + (endX - x) * i / 12, y + (endY - y) * i / 12, true);
      await view.evaluate("new Promise(r => requestAnimationFrame(() => r(true)))");
    }
    if (wire) {
      await frames();
      await wait("document.querySelector(" + JSON.stringify(to) + ")?.classList.contains('wire-drop-target')", "highlight the wire under the pointer");
      // A trackpad can still send wheel events while the button is down.
      const viewport = () => run("return document.querySelector('.react-flow__viewport').style.transform");
      const before = await viewport();
      await browser.send("Input.dispatchMouseEvent", {
        type: "mouseWheel", x: endX, y: endY, buttons: 1, deltaX: 0, deltaY: 200,
      });
      await frames();
      assert.equal(await viewport(), before, "keep the highlighted wire under the pointer during a drag");
    }
    if (interrupt) await interrupt();
    await mouse("mouseReleased", endX, endY, false);
    await frames();
  };
  // Palette items drag with pointer events, so drive them with real mouse
  // input at workbench coordinates. Releasing the button is the drop.
  async function paletteDrop(from, to, compatible = true, expected, via, segment) {
    await run("document.querySelector(" + JSON.stringify(from) + ").scrollIntoView({block:'center'})");
    await frames();
    await still();
    const [x, y] = await point(from);
    // Overview reveals compatible port labels when the drag starts.
    let [endX, endY] = to.includes(".port") ? [x, y] : await point(to, true, segment);
    const move = async (px, py) => {
      await mouse("mouseMoved", px, py, true);
      await frames();
    };
    try {
      await press(x, y);
      await frames();
      await move(x + 12, y);
      await move(x + 27, y);
      await wait("document.body.classList.contains('palette-dragging')", "start palette drag " + from);
      if (to.includes(".port")) [endX, endY] = await point(to, true);
      if (via) {
        await move(...await point(via.wire, true));
        await feedback(via.label, "GLSL");
        await wait("document.querySelector(" + JSON.stringify(via.wire) + ")?.classList.contains('wire-drop-target')", "first wire");
      }
      await move(endX, endY);
      if (to === ".react-flow__pane") {
        // Cross the pane in several frames, as a hand would.
        for (const dx of [-4, -2, 0]) await move(endX + dx, endY);
        await wait("!!document.querySelector('.placement-ghost')", "show the input placement for " + from);
      } else if (to.includes(".target") || to.includes(".port")) {
        const highlighted = "!!document.querySelector('.target.input-drop-ready.input-drop-target')";
        if (compatible) await wait(highlighted, "highlight input for " + from);
        else assert(!await run("return " + highlighted), "reject incompatible socket");
      } else if (compatible) {
        await wait("document.querySelector(" + JSON.stringify(to) + ")?.classList.contains('wire-drop-target')", "highlight wire for " + from);
      } else {
        assert(!await run("return !!document.querySelector('.wire-drop-target')"), "reject the incompatible operation");
      }
      if (expected) {
        await feedback(...expected);
        assert.equal(await run("return document.querySelectorAll('.wire-drop-target').length"), 1);
        if (via) await screenshot("insert-feedback");
      }
      if (!compatible) assert(!await run("return !!document.querySelector('.wire-feedback')"));
    } finally {
      await mouse("mouseReleased", endX, endY, false);
    }
    await frames();
    assert(!await run("return document.body.classList.contains('palette-dragging')"), "the drop ends the drag");
    assert(!await run("return !!document.querySelector('.wire-feedback')"));
  }
  return { browser, run, wait, frames, screenshot, click, mouse, press, still, point, drag, paletteDrop, alt, feedback };
}

async function exerciseTrace(wave, replace, { click, wait, run, frames, screenshot, browser, still }) {
  // The earlier debug-info command leaves a workbench notification over
  // the bottom-right canvas tools, outside the webview's hit-test area.
  await vscode.commands.executeCommand("notifications.clearAll");
  const fixture = [
    "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
    "{",
    "    return vec4(sin(uv.x), cos(uv.x), abs(uv.x), uv.y);",
    "}",
  ].join("\n");
  await replace(wave, wave.getText(), fixture);
  await wait("!!document.querySelector('.node[data-label=\"sin(uv.x)\"]')", "load three users of X");
  await frames();
  await click("#fit");
  // On a wide, maximized workbench Fit may already produce the same camera
  // as Frame. Begin from a different zoom so this assertion exercises a
  // meaningful camera change on both installed and development hosts.
  const fitView = await run("return document.querySelector('.react-flow__viewport').style.transform");
  await click("#zoom-out");
  await wait("document.querySelector('.react-flow__viewport').style.transform !== " + JSON.stringify(fitView), "zoom out before framing");
  await still();
  const before = wave.version;
  const geometry = () => run(`
    return [...document.querySelectorAll(".react-flow__viewport, .react-flow__node")].map(el => el.style.transform);
  `);
  const initial = await geometry();
  const key = async (key, code, windowsVirtualKeyCode, modifiers = 0) => {
    for (const type of ["keyDown", "keyUp"]) {
      await browser.send("Input.dispatchKeyEvent", { type, key, code, windowsVirtualKeyCode, modifiers });
    }
    await frames();
  };
  await click('.node[data-label="sin(uv.x)"] strong');
  assert(await run(`
    const input = document.querySelector('.coordinate[data-trace=upstream] .react-flow__edge-path');
    const output = document.querySelector('[data-trace=downstream] .react-flow__edge-path');
    const other = document.querySelector('.coordinate[data-trace=other]');
    return input && output && other && getComputedStyle(input).strokeDasharray !== "none"
      && getComputedStyle(output).strokeDasharray === "none" && getComputedStyle(input).strokeWidth === "3px"
      && getComputedStyle(other.querySelector("path")).strokeWidth === "1px" && getComputedStyle(input).stroke === getComputedStyle(other.querySelector("path")).stroke
      && document.querySelectorAll(".react-flow__edge.coordinate[data-trace=upstream]").length === 1
      && !!document.querySelector('[data-trace=upstream] .node[data-label="vec2 uv"]')
      && !!document.querySelector('[data-trace=downstream] .node[data-boundary=pixel]');
  `), "paint the selected path in both directions and retain its type color");
  await screenshot("trace");
  await click('.node[data-label="vec2 uv"] strong');
  const all = "document.querySelectorAll('.coordinate[data-trace=downstream]').length === 4";
  await wait(all, "all four uses of uv");
  const labels = [];
  await key("]", "BracketRight", 221);
  // A diagnostic refresh republishes the same version while the user is
  // stepping. It must not return them to the first wire.
  const diagnostics = vscode.languages.createDiagnosticCollection("trace-test");
  try {
    await run(`
      window.traceRefreshed = false;
      function observe({ data }) {
        if (data.type !== "snapshot") return;
        window.traceRefreshed = true;
        window.removeEventListener("message", observe);
      }
      window.addEventListener("message", observe);
    `);
    diagnostics.set(wave.uri, [new vscode.Diagnostic(new vscode.Range(0, 0, 0, 4), "Trace test")]);
    await wait("window.traceRefreshed", "refresh diagnostics during trace");
  } finally {
    diagnostics.dispose();
  }
  for (let i = 0; i < 4; i++) {
    if (i) await click("#trace-next");
    assert.equal(await run("return document.querySelector('#trace-count').textContent"), (i + 1) + "/4");
    assert.equal(await run("return document.querySelectorAll('.coordinate[data-trace=downstream]').length"), 1);
    labels.push(await run("return document.querySelector('#trace-detail span').textContent"));
  }
  assert.equal(new Set(labels.filter(label => label.startsWith("uv.X → "))).size, 3, JSON.stringify(labels));
  assert.equal(labels.filter(label => label.startsWith("uv.Y → ")).length, 1);
  await click("#trace-prev");
  assert.equal(await run("return document.querySelector('#trace-detail span').textContent"), labels[2]);
  await key("[", "BracketLeft", 219);
  assert.equal(await run("return document.querySelector('#trace-detail span').textContent"), labels[1]);
  await screenshot("trace-step");
  await key("f", "KeyF", 70);
  await wait("document.querySelector('.react-flow__viewport').style.transform !== " + JSON.stringify(initial[0]), "frame changes the camera");
  const framed = await geometry();
  assert.notEqual(framed[0], initial[0], "frame moves the viewport");
  assert.deepEqual(framed.slice(1), initial.slice(1), "frame leaves every card in place");
  assert.equal(await run("return document.querySelector('#trace-detail span').textContent"), labels[1]);
  assert(await run(`
    const graph = document.querySelector("#graph").getBoundingClientRect();
    const cards = document.querySelectorAll(".react-flow__node[data-trace], .node[aria-pressed=true]");
    return cards.length >= 2 && [...cards].every(card => {
      const box = card.getBoundingClientRect();
      return box.left > graph.left && box.right < graph.right && box.top > graph.top && box.bottom < graph.bottom;
    });
  `), "the whole stepped path fits");
  await screenshot("frame-branch");
  await click("#frame-branch");
  await key("F", "KeyF", 70, 8);
  assert.deepEqual(await geometry(), initial, "repeated framing retains the original view");
  assert(await run("return document.querySelector('#restore-view').hidden"));
  console.log("SHADER_GRAPH_FRAME passed stepped branch, keyboard, toolbar and exact restore");
  await key("Escape", "Escape", 27);
  await wait(all, "restore all paths");
  assert(await run("return document.querySelector('.node[aria-pressed=true]').dataset.label === 'vec2 uv'"));
  assert.deepEqual(await geometry(), initial, "tracing does not move the camera or nodes");
  await click("#trace-next");
  await wait("document.querySelector('#trace-count').textContent === '1/4'", "step before framing");
  await click("#frame-branch");
  await key("]", "BracketRight", 221);
  await wait("document.querySelector('#trace-count').textContent === '2/4'", "step with Frame focused");
  await key("[", "BracketLeft", 219);
  await wait("document.querySelector('#trace-count').textContent === '1/4'", "step back with Frame focused");
  await key("Escape", "Escape", 27);
  await wait(all, "Escape after clicking Frame restores all paths");
  assert(await run("return document.querySelector('#trace-detail').hidden"));
  await click("#restore-view");
  assert.deepEqual(await geometry(), initial);
  await click(".react-flow__edge.coordinate", true);
  assert(await run("return !!document.querySelector('.picked-wire')"));
  await key("f", "KeyF", 70);
  assert.notEqual((await geometry())[0], initial[0], "a directly selected wire can be framed");
  await click("#restore-view");
  assert.deepEqual(await geometry(), initial);
  assert.equal(wave.version, before, "tracing creates no shader edits");
  console.log("SHADER_GRAPH_TRACE passed direction, three X users, Y isolation, stepping and stable geometry");
}

async function exerciseInspectorWiring(view, wave, original, { replace, contains }) {
  const { browser, run, wait, frames, screenshot, click, mouse, press, still, point, drag, paletteDrop, alt, feedback } = await pointerTools(view);
  const inspect = () => run(`
    const nodes = [...document.querySelectorAll('.node')].filter(n => n.matches('.draft,[data-builtin=Cosine],[aria-pressed=true]') || n.querySelector('.source[data-handleid=x]'));
    return JSON.stringify({
      transform: document.querySelector('.react-flow__viewport').style.transform,
      status: document.querySelector('#status').textContent,
      nodes: nodes.map(n => { const b = n.getBoundingClientRect(); return [n.dataset.label, n.querySelector('strong')?.textContent, Math.round(b.left), Math.round(b.top), n.getAttribute('aria-pressed')]; })
    });
  `);
  const layout = await vscode.commands.executeCommand("vscode.getEditorLayout");
  const source = await fs.readFile(path.join(path.dirname(wave.uri.fsPath), "subgraphs.glsl"), "utf8");
  try {
    await vscode.commands.executeCommand("workbench.action.closeSidebar");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    await vscode.commands.executeCommand("vscode.setEditorLayout", { orientation: 0, groups: [{ size: 0.32 }, { size: 0.68 }] });
    await exerciseTrace(wave, replace, { click, wait, run, frames, screenshot, browser, still });
    await undo(original.toString(), "0.01");
    assert(!wave.isDirty, "one undo removes the fixture after tracing");
    await replace(wave, original.toString(), source);
    await waitFor(() => contains(view, "cos(y)"), "two-result fixture");
    await click("#fit");
    const baseline = wave.getText();
    const compact = await run("return parseInt(document.querySelector('#status').textContent)");
    assert(await run(`
      const cards = document.querySelectorAll('.node');
      return cards.length === ${compact} && !document.querySelector('.node:is([data-kind=type],[data-kind=type_specifier],[data-kind=comment])')
        && document.querySelector('.node[data-builtin=Cosine] .result-field')?.value === 'b'
        && document.querySelector('.node[data-builtin=Cosine] .result-type')?.innerText === '· float'
        && !document.querySelector('.node:is([data-label="uv.x"],[data-label="uv.y"],[data-label="x"],[data-label="y"],[data-label="b"],[data-kind=local_declaration])')
        && document.querySelectorAll('.node[data-label="vec2 uv"]').length === 1;
    `), "count compact cards and keep local names on the canvas");
    await click("#syntax");
    await click("#fit");
    await wait("!!document.querySelector('.node[data-kind=type_specifier][data-label=float]')", "type detail in Syntax");
    const syntax = await run("return parseInt(document.querySelector('#status').textContent)");
    assert(syntax > compact);
    await click("#syntax");
    await click("#fit");
    await wait("parseInt(document.querySelector('#status').textContent) === " + compact, "compact card count restored");
    assert.equal(wave.getText(), baseline);
    console.log("SHADER_GRAPH_COMPACT", { compact, syntax });
    const cosine = '.node[data-builtin="Cosine"]';
    const split = '.node[data-kind=function_call]:has(.source[data-handleid=x])';
    const uv = '.node[data-label="vec2 uv"]';
    const helper = ".node:has(.drill)";
    for (const label of ["signalA(x)", "cos(y)"]) {
      await click('.node[data-label="' + label + '"] strong');
      for (const [key, expected] of [["ArrowLeft", "vec2 uv"], ["ArrowRight", label],
        ["ArrowRight", "vec4(a, b, 0.0, 1.0)"], ["ArrowLeft", label]]) {
        for (const type of ["keyDown", "keyUp"]) {
          await browser.send("Input.dispatchKeyEvent", { type, key, code: key,
            windowsVirtualKeyCode: key === "ArrowLeft" ? 37 : 39 });
        }
        await wait(`document.activeElement.matches('.node[aria-pressed=true]')
          && document.activeElement.dataset.label === ${JSON.stringify(expected)}`, "keyboard travel to " + expected);
      }
    }
    assert.equal(wave.getText(), baseline);
    const geometry = async (receiver, sender) => run(`
      const position = selector => {
        const b = document.querySelector(selector).getBoundingClientRect();
        return [Math.round(b.left), Math.round(b.top)];
      };
      return {
        viewport: document.querySelector('.react-flow__viewport').style.transform,
        receiver: position(${JSON.stringify(receiver)}),
        sender: position(${JSON.stringify(sender)}),
        output: position('.node[data-boundary=pixel]'),
      };
    `);
    async function add(receiver, name, channel) {
      await click(receiver + " strong");
      if (await run("return document.querySelector('#inspector').hidden")) await click("#details");
      const action = '#inspector [aria-label^="Connections for ' + name + ' · input"]';
      await wait("!!document.querySelector(" + JSON.stringify(action) + ")", "Inspector port " + name);
      await click(action);
      await wait("!!document.querySelector('#wire-menu[open] input')", "connection picker");
      await browser.send("Input.insertText", { text: "split vec2" });
      const choice = "#wire-menu section button:nth-of-type(" + (channel === "x" ? 1 : 2) + ")";
      await wait("document.querySelector(" + JSON.stringify(choice) + ")?.textContent === 'Add · Split Vec2 · "
        + channel.toUpperCase() + "'", "choose Split Vec2 " + channel);
      await click(choice);
      await waitFor(() => contains(view, "Split Vec2"), "split placed");
      await frames();
      assert.equal(wave.getText(), baseline);
      return geometry(receiver, ".draft");
    }
    async function verify(receiver, input, channel, before, expected) {
      await waitFor(() => wave.getText() === expected, "write only the requested channel");
      const summary = "Split Vec2 · " + channel.toUpperCase() + " → " + input;
      await wait("document.querySelector('#inspector .inspect-wire')?.textContent === " + JSON.stringify(summary), summary);
      await frames();
      assert.deepEqual(await geometry(receiver, split), before, "drop preserves the viewport, both endpoints and output");
      assert(await run(`
        const target = document.querySelector(${JSON.stringify(receiver)} + '[aria-pressed=true] .target.connectable');
        const node = document.querySelector(${JSON.stringify(split)});
        const output = node?.querySelector('.source[data-handleid=${channel}]');
        const edge = document.querySelector('.react-flow__edge.channel path.react-flow__edge-path');
        if (!target || !output || node.querySelector('strong').textContent !== "Split Vec2" || !edge) return false;
        function touches(port, distance) {
          const p = edge.getPointAtLength(distance).matrixTransform(edge.getScreenCTM());
          const b = port.getBoundingClientRect();
          return Math.hypot(p.x - b.x - b.width / 2, p.y - b.y - b.height / 2) < 9;
        }
        return touches(output, 0) && touches(target, edge.getTotalLength()) && !document.querySelector(".draft");
      `), "painted wire touches the selected sockets");
      assert.deepEqual(await fs.readFile(wave.uri.fsPath), original, "the shader remains unsaved");
    }
    async function undo(text, label, command = "undo") {
      await textHistory(wave, command);
      await waitFor(async () => wave.getText() === text && await contains(view, label), command + " to " + label);
      await frames();
    }
    async function checkChannel(channel, receiver) {
      assert(await run(`
        const output = document.querySelector(${JSON.stringify(uv + " .source[data-handleid=" + channel + "]")});
        const target = document.querySelector(${JSON.stringify(receiver + " .target.connectable")});
        if (!output?.classList.contains("connectable") || !target) return false;
        function touches(path, port, distance) {
          const p = path.getPointAtLength(distance).matrixTransform(path.getScreenCTM());
          const b = port.getBoundingClientRect();
          return Math.hypot(p.x - b.x - b.width / 2, p.y - b.y - b.height / 2) < 8;
        }
        return [...document.querySelectorAll('.react-flow__edge.coordinate path.react-flow__edge-path')].some(path =>
          touches(path, output, 0) && touches(path, target, path.getTotalLength()));
      `), channel + " connects to " + receiver);
    }
    await checkChannel("x", helper);
    await checkChannel("y", cosine);
    await screenshot("uv");
    await click(uv + " strong");
    await run(`
      document.querySelector('.node[data-label="cos(y)"]').dispatchEvent(
        new MouseEvent("click", { bubbles: true, shiftKey: true }));
      const graph = document.querySelector("#graph");
      graph.focus();
      graph.dispatchEvent(new KeyboardEvent("keydown", { key: "d", ctrlKey: true, bubbles: true }));
    `);
    await wait("document.querySelector('.draft[data-label=Cosine] .unlink')?.textContent === 'Y ×'",
      "duplicate keeps the folded UV.Y wire");
    assert.equal(await run("return document.querySelectorAll('.draft').length"), 1);
    assert.equal(wave.getText(), baseline);
    await run("document.querySelector('.draft [aria-label=\"Discard draft\"]').click()");
    await wait("!document.querySelector('.draft')", "discard duplicate without losing UV");
    await click("#fit");
    const outputX = uv + " .source[data-handleid=x]";
    const pane = ".react-flow__pane";
    const picker = "#wire-menu.wire-create[open]";
    const key = async (key, windowsVirtualKeyCode) => {
      for (const type of ["keyDown", "keyUp"]) {
        await browser.send("Input.dispatchKeyEvent", { type, key, code: key, windowsVirtualKeyCode });
      }
      await frames();
    };
    const startVersion = wave.version;
    const startGeometry = await geometry(cosine, uv);
    const startCount = await run("return document.querySelectorAll('.node').length");
    await drag(outputX, cosine + " strong");
    assert(!await run("return !!document.querySelector('#wire-menu[open]')"), "ignore a missed socket on a card");
    await drag(outputX, pane, false, () => key("Escape", 27));
    assert(!await run("return !!document.querySelector('#wire-menu[open]')"), "Escape during the drag cancels the release");
    await drag(outputX, pane);
    await wait("document.activeElement.matches('#wire-menu.wire-create[open] input')", "focus the compatible node search");
    assert(await run(`
      const menu = document.querySelector("#wire-menu");
      const bounds = menu.getBoundingClientRect();
      return bounds.left >= 0 && bounds.top >= 0 && bounds.right <= innerWidth && bounds.bottom <= innerHeight
        && !!menu.querySelector('[data-operation=sin]') && !menu.querySelector('[data-operation=splitVec2],[data-operation=float]')
        && menu.querySelectorAll('[data-operation=subtract]').length === 2;
    `), "float-compatible inputs only, including both subtract operands");
    await screenshot("wire-picker");
    await key("Escape", 27);
    await wait("!document.querySelector('#wire-menu[open]')", "dismiss node creation");
    assert.equal(await run("return document.querySelectorAll('.node').length"), startCount);
    assert.deepEqual(await geometry(cosine, uv), startGeometry);
    assert.equal(wave.version, startVersion);
    await drag(outputX, pane);
    await wait("!!document.querySelector('" + picker + "')", "reopen at the pointer");
    await browser.send("Input.insertText", { text: "sine" });
    await wait("document.querySelector('#wire-menu section button')?.dataset.operation === 'sin'", "prefer Sine over Cosine");
    await key("Enter", 13);
    await wait("document.querySelector('.draft[data-label=Sine] .unlink')?.textContent === 'X ×'", "attach UV.X to Sine");
    await frames();
    assert.deepEqual(await geometry(cosine, uv), startGeometry, "placing the draft preserves the camera and existing nodes");
    assert.equal(wave.version, startVersion);
    await screenshot("wire-created");
    await drag(".draft[data-label=Sine] .source", pane);
    await wait("document.activeElement.matches('#wire-menu.wire-create[open] input')", "create from a draft");
    await browser.send("Input.insertText", { text: "subtract" });
    await click("#wire-menu [data-operation=subtract][data-input=b]");
    await wait("!!document.querySelector('.draft[data-label=Subtract] [aria-label=\"Disconnect B\"]')", "wire the second operand");
    assert(!await run("return !!document.querySelector('.draft[data-label=Subtract] [aria-label=\"Disconnect A\"]')"));
    assert.equal(wave.version, startVersion);
    await click(".draft[data-label=Subtract] [aria-label='Discard draft']");
    await wait("document.querySelectorAll('.draft').length === 1", "discard only the downstream draft");
    await drag(".draft[data-label=Sine] .source", cosine + " .target");
    const wired = baseline.replace("cos(y)", "cos(sin(uv.x))");
    await waitFor(() => wave.getText() === wired && contains(view, "cos(sin(uv.x))"), "commit the created branch");
    await undo(baseline, "cos(y)");
    await click("#fit");
    await drag(outputX, pane);
    await wait("!!document.querySelector('" + picker + "')", "open before a source change");
    await run("window.oldChoice = document.querySelector('#wire-menu [data-operation=sin]')");
    await replace(wave, "cos(y)", "cos(0.25)");
    await waitFor(() => contains(view, "cos(0.25)"), "refresh while choosing an operation");
    assert(!await run("return !!document.querySelector('#wire-menu[open]')"));
    await run("window.oldChoice.click(); delete window.oldChoice");
    await frames();
    assert(!await run("return !!document.querySelector('.draft')"), "an obsolete choice cannot create a draft");
    assert.equal(wave.getText(), baseline.replace("cos(y)", "cos(0.25)"));
    await undo(baseline, "cos(y)");
    await click("#fit");
    const inspectorClosed = await run("return document.querySelector('#inspector').hidden");
    for (const [operation, symbol] of [["subtract", "-"], ["divide", "/"]]) {
      await click(uv + " strong");
      await run(`document.querySelector('${outputX}').focus()`);
      await wait(`document.activeElement.matches('${outputX}')`, "focus UV.X for " + operation);
      await key("Enter", 13);
      await wait("document.activeElement.matches('#wire-menu[open] input')", "keyboard connection search");
      const buttons = "#wire-menu section [data-operation=" + operation + "]";
      assert.equal(await run(`return document.querySelectorAll('${buttons}').length`), 1);
      await browser.send("Input.insertText", { text: operation });
      await wait(`document.querySelectorAll('${buttons}').length === 2`, "search reveals both operands");
      await key("ArrowDown", 40);
      await key("ArrowDown", 40);
      assert.equal(await run("return document.activeElement.dataset.input"), "b");
      await key("Enter", 13);
      await wait("document.querySelector('.draft .unlink')?.textContent === 'X ×'", "UV.X on B");
      await frames();
      assert(await run(`
        const draft = document.querySelector(".draft").getBoundingClientRect();
        return [...document.querySelectorAll(".node:not(.draft)")].every(card => {
          const box = card.getBoundingClientRect();
          return box.right <= draft.left || draft.right <= box.left || box.bottom <= draft.top || draft.bottom <= box.top;
        });
      `), operation + " leaves the other cards reachable");
      await run(`
        const field = document.querySelector(".draft .scalar");
        field.focus();
        field.value = "0.75";
        field.blur();
      `);
      await wait("document.querySelector('.draft .scalar')?.value === '0.75'", "set the first operand");
      await run('document.querySelector(".draft .source").focus()');
      await key("Enter", 13);
      await browser.send("Input.insertText", { text: "Connect · Cosine" });
      await key("Enter", 13);
      const expression = "cos((0.75 " + symbol + " uv.x))";
      await waitFor(async () => wave.getText() === baseline.replace("cos(y)", expression)
        && await contains(view, expression) && !await run("return !!document.querySelector('.draft')"),
      "preserve " + operation + " order and consume the draft");
      await undo(baseline, "cos(y)");
      await click("#fit");
    }
    if (inspectorClosed && !await run("return document.querySelector('#inspector').hidden")) {
      await click("#close-inspector");
      await click("#fit");
    }
    console.log("SHADER_GRAPH_OPERANDS passed keyboard Subtract.B, Divide.B, exact GLSL and undo");
    console.log("SHADER_GRAPH_WIRE_CREATE passed native drop, compatible inputs, cancel, Enter, exact GLSL and undo");
    const branch = async receiver => {
      const id = await run("return document.querySelector(" + JSON.stringify(receiver + " .target") + ").dataset.handleid");
      return '.react-flow__edge[data-id="' + id + '"]';
    };
    const prior = await geometry(cosine, uv);
    await drag(cosine + " strong", await branch(helper), true, async () => {
      await feedback("Move Cosine → signalA · v", "GLSL");
      await alt(true);
      await feedback("Move only", "Keep existing connections");
      assert(!await run("return !!document.querySelector('.wire-drop-target')"));
      await alt(false);
      await feedback("Move Cosine → signalA · v", "GLSL");
      await run('window.dispatchEvent(new Event("blur"))');
      assert(!await run("return !!document.querySelector('.wire-drop-target, .wire-feedback')"));
    });
    assert.deepEqual(await geometry(cosine, uv), prior, "canceled wire drag restores the card and viewport");
    assert.equal(wave.getText(), baseline);
    const across = baseline.replace("signalA(x)", "signalA(cos(x))").replace("cos(y)", "y");
    await drag(cosine + " strong", await branch(helper), true);
    await waitFor(() => wave.getText() === across && contains(view, "signalA(cos(x))"), "move the original cosine");
    await frames();
    await checkChannel("x", cosine);
    await undo(baseline, "cos(y)");
    const callMoved = baseline.replace("signalA(x)", "x").replace("cos(y)", "cos(signalA(y))");
    await drag(helper + " strong", await branch(cosine), true);
    await waitFor(() => wave.getText() === callMoved && contains(view, "cos(signalA(y))"), "move a checked helper call");
    await undo(baseline, "signalA(x)");
    const initial = await geometry(cosine, uv);
    await drag(uv + " .source[data-handleid=x]", cosine + " .target");
    await waitFor(() => wave.getText() === baseline.replace("cos(y)", "cos(uv.x)") && contains(view, "cos(uv.x)"), "rewire only the cosine input");
    await frames();
    await checkChannel("x", cosine);
    if (process.env.TUA_TEST_CONNECTIONS) {
      await fs.writeFile(process.env.TUA_TEST_CONNECTIONS + "-uv.glsl", wave.getText());
    }
    assert.deepEqual(await geometry(cosine, uv), initial);
    const dropVersion = wave.version;
    await click("#show-palette");
    await click("#fit");
    const first = await branch(helper);
    const second = await branch(cosine);
    const beforeDrop = await geometry(cosine, uv);
    await paletteDrop('[data-item="preview"]', second, true, ["Inspect only → Cosine · Angle", "Code Preview"]);
    await wait("document.querySelector('.code-card pre')?.textContent === 'uv.x'", "wire drop previews only the X channel");
    const routed = async (picked, other) => {
      await wait("document.querySelector(" + JSON.stringify(picked) + ")?.classList.contains('preview-out')", "split the chosen branch");
      assert(await run(`
        return document.querySelectorAll(".react-flow__edge.preview-out").length === 1
          && document.querySelectorAll(".react-flow__edge.preview-wire").length === 1
          && !document.querySelector(${JSON.stringify(other)}).classList.contains("preview-out")
          && !document.querySelector(".wire-drop-target, .dragging-wire-node, #graph.nowheel");
      `), "keep the other branch direct and clear the hover state");
      assert.deepEqual(await geometry(cosine, uv), beforeDrop, "don't move the shader or camera");
      assert.equal(wave.version, dropVersion);
    };
    await routed(second, first);
    await screenshot("wire-drop");
    await click(".code-card .code-ports button");
    const previewView = await geometry(cosine, uv);
    assert.notEqual(previewView.viewport, beforeDrop.viewport, "preview frames the tapped branch");
    assert(await run(`
      const graph = document.querySelector("#graph").getBoundingClientRect();
      const cards = [".code-card", ${JSON.stringify(uv)}, ${JSON.stringify(cosine)}, ".node[data-boundary=pixel]"];
      return document.querySelector(".code-card pre").textContent === "uv.x" && cards.every(selector => {
        const b = document.querySelector(selector).getBoundingClientRect();
        return b.left > graph.left && b.right < graph.right && b.top > graph.top && b.bottom < graph.bottom;
      });
    `), "keep preview, producer, chosen operation and pixel output in view beside the palette");
    await screenshot("frame-preview");
    await click("#restore-view");
    await routed(second, first);
    console.log("SHADER_GRAPH_PREVIEW_FRAME passed specific X tap, preview text and exact restore");
    await drag(".code-card .code-header strong", first, true);
    await routed(first, second);
    try {
      await drag(".code-card .code-header strong", second, true, async () => {
        await feedback("Inspect only → Cosine · Angle", "Code Preview");
        await alt(true);
        await feedback("Move only", "Keep existing connections");
      });
    } finally {
      await alt(false);
    }
    await routed(first, second);
    await click(".code-card [aria-label='Remove preview']");
    await checkChannel("x", helper);
    await checkChannel("x", cosine);
    assert.equal(wave.version, dropVersion);
    await paletteDrop('[data-item="normalizeVec2"]', second, false);
    assert.equal(wave.version, dropVersion);
    assert(!await run("return !!document.querySelector('.draft')"), "a mismatch must not place a draft");
    const fanout = wave.getText();
    const wrapped = baseline.replace("cos(y)", "cos(sin(uv.x))");
    await paletteDrop('[data-item="sin"]', second, true, ["Insert Sine → Cosine · Angle", "GLSL"], {
      wire: first, label: "Insert Sine → signalA · v",
    });
    await waitFor(() => wave.getText() === wrapped && contains(view, "cos(sin(uv.x))"), "insert sine on one branch");
    await frames();
    const sine = '.node[data-label="sin(uv.x)"]';
    await checkChannel("x", sine);
    await checkChannel("x", helper);
    assert.equal((await geometry(cosine, uv)).viewport, beforeDrop.viewport);
    assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
    await screenshot("insert-sine");
    if (process.env.TUA_TEST_CONNECTIONS) {
      await fs.writeFile(process.env.TUA_TEST_CONNECTIONS + "-sine.glsl", wave.getText());
    }
    const moved = fanout.replace("signalA(x)", "signalA(sin(x))");
    await drag(sine + " strong", await branch(helper), true);
    await waitFor(() => wave.getText() === moved && contains(view, "signalA(sin(x))"), "move sine to the helper branch");
    await frames();
    await checkChannel("x", cosine);
    await checkChannel("x", '.node[data-label="sin(x)"]');
    assert.equal((await geometry(cosine, uv)).viewport, beforeDrop.viewport);
    assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
    await screenshot("move-sine");
    if (process.env.TUA_TEST_CONNECTIONS) {
      await fs.writeFile(process.env.TUA_TEST_CONNECTIONS + "-moved.glsl", wave.getText());
    }
    await undo(wrapped, "cos(sin(uv.x))");
    await undo(moved, "signalA(sin(x))", "redo");
    await undo(wrapped, "cos(sin(uv.x))");
    await undo(fanout, "cos(uv.x)");
    await undo(wrapped, "cos(sin(uv.x))", "redo");
    await undo(fanout, "cos(uv.x)");
    await paletteDrop('[data-item="cos"]', await branch(helper));
    const withCosine = fanout.replace("signalA(x)", "signalA(cos(x))");
    await waitFor(() => wave.getText() === withCosine && contains(view, "signalA(cos(x))"), "keep the local input when inserting cosine");
    await frames();
    await checkChannel("x", '.node[data-label="cos(x)"]');
    await undo(fanout, "signalA(x)");
    await paletteDrop('[data-item="call:signalA"]', await branch(cosine), true, ["Insert signalA → Cosine · Angle", "GLSL"]);
    await waitFor(() => wave.getText() === fanout.replace("cos(uv.x)", "cos(signalA(uv.x))")
      && contains(view, "cos(signalA(uv.x))"), "insert a matching earlier helper");
    await undo(fanout, "cos(uv.x)");
    console.log("SHADER_GRAPH_INSERT passed typed palette drops, mismatch rejection, aliases, fan-out, viewport, undo and redo");
    const addCos = '[data-item="cos"] + .add-center';
    const draftCos = ".draft[data-label=Cosine]";
    const placeCos = async () => {
      await run("document.querySelector(" + JSON.stringify(addCos) + ").scrollIntoView({block:'center'})");
      await frames();
      await click(addCos);
      await wait("!!document.querySelector('.draft[data-label=Cosine]')", "create a cosine draft");
      if (!await run("return document.querySelector('#inspector').hidden")) await click("#close-inspector");
      await click("#fit");
    };
    await placeCos();
    const beforeMove = await geometry(draftCos, uv);
    const moveVersion = wave.version;
    try {
      await drag(draftCos + " strong", await branch(helper), true, async () => {
        await feedback("Insert Cosine → signalA · v", "GLSL");
        await alt(true);
        await feedback("Move only", "Keep existing connections");
        assert(!await run("return !!document.querySelector('.wire-drop-target')"));
        await screenshot("move-only");
      });
    } finally {
      await alt(false);
    }
    const afterMove = await geometry(draftCos, uv);
    assert.notDeepEqual(afterMove.receiver, beforeMove.receiver);
    assert.equal(afterMove.viewport, beforeMove.viewport);
    assert.equal(wave.version, moveVersion);
    assert.equal(wave.getText(), fanout);
    assert(!await run("return !!document.querySelector('.wire-feedback, .wire-drop-target, .draft .unlink')"));
    await click(draftCos + " [aria-label='Discard draft']");
    await wait("!document.querySelector('.draft')", "discard the moved draft");
    await placeCos();
    await drag(draftCos + " strong", await branch(helper), true);
    await waitFor(() => wave.getText() === withCosine && contains(view, "signalA(cos(x))"), "apply the existing draft");
    await wait("!document.querySelector('.draft')", "consume the inserted draft exactly once");
    await undo(fanout, "signalA(x)");
    console.log("SHADER_GRAPH_MOVE passed authored and draft drags, branch isolation, viewport, undo and redo");
    const draftVersion = wave.version;
    await placeCos();
    await drag(uv + " .source[data-handleid=y]", draftCos + " .target");
    await wait("!!document.querySelector('.draft[data-label=Cosine] .unlink')", "connect UV Y to the draft");
    await paletteDrop('[data-item="sin"]', await branch(draftCos), true, ["Insert Sine → Cosine · Angle", "Draft"]);
    await wait("document.querySelector('.draft[data-label=Sine] .unlink')?.textContent.startsWith('Y')"
      + " && document.querySelector('.draft[data-label=Cosine] .unlink')?.textContent.startsWith('OUT')", "split the draft wire");
    assert.equal(wave.version, draftVersion);
    await drag(draftCos + " .source", cosine + " .target");
    await waitFor(() => wave.getText() === fanout.replace("cos(uv.x)", "cos(cos(sin(uv.y)))")
      && contains(view, "cos(cos(sin(uv.y)))"), "commit both connected drafts at once");
    await undo(fanout, "cos(uv.x)");
    console.log("SHADER_GRAPH_FEEDBACK passed destination, preview, draft, Alt toggle, move-only release and cleanup");
    console.log("SHADER_GRAPH_DRAFT_INSERT passed inserting on a draft wire and committing in one edit");
    // Escape and releasing over the palette both cancel a drag without an
    // edit, a new card, a stray ghost or the click that would add the node.
    const cards = () => run("return document.querySelectorAll('.react-flow__node').length");
    const unchanged = [wave.version, await cards()];
    const startDrag = async beforeMove => {
      const [x, y] = await point('[data-item="sin"]');
      await press(x, y);
      await beforeMove?.();
      await mouse("mouseMoved", x + 30, y, true);
      await frames();
      await wait("document.body.classList.contains('palette-dragging')", "start a palette drag to cancel");
    };
    const dragging = "document.body.classList.contains('palette-dragging') || !!document.querySelector('.placement-ghost')";
    await startDrag();
    const [paneX, paneY] = await point(".react-flow__pane", true);
    await mouse("mouseMoved", paneX, paneY, true);
    await frames();
    await wait("document.body.dataset.dropEffect === 'copy' && !!document.querySelector('.placement-ghost')", "copy cursor over the canvas");
    for (const type of ["keyDown", "keyUp"]) {
      await browser.send("Input.dispatchKeyEvent", { type, key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    }
    await wait("!(" + dragging + ")", "Escape cancels the palette drag");
    assert.match(await run("return document.querySelector('#toast-text').textContent"), /Placement canceled/);
    await mouse("mouseReleased", paneX, paneY, false);
    await frames();
    assert.deepEqual([wave.version, await cards()], unchanged, "Escape leaves the shader and canvas unchanged");
    await startDrag();
    const [listX, listY] = await point("#palette-items");
    await mouse("mouseMoved", listX, listY, true);
    await frames();
    assert.equal(await run("return document.body.dataset.dropEffect"), "none", "no-drop cursor over the palette");
    await mouse("mouseReleased", listX, listY, false);
    await frames();
    assert(!await run("return " + dragging), "releasing over the palette ends the drag");
    assert.deepEqual([wave.version, await cards()], unchanged, "releasing over the palette changes nothing");
    console.log("SHADER_GRAPH_PALETTE_CANCEL passed Escape and palette release without edits, cards or clicks");
    // An edit elsewhere rebuilds the palette. A row pressed just before it
    // must still start its drag.
    await run(`document.querySelector('[data-item="sin"]').dataset.before = "true"`);
    await startDrag(async () => {
      await replace(wave, wave.getText(), fanout + "\n");
      await wait(`!document.querySelector('[data-item="sin"]').dataset.before && !document.querySelector('[data-item="sin"]').disabled`,
        "rebuild the pressed row");
    });
    const [releaseX, releaseY] = await point("#palette-items");
    await mouse("mouseMoved", releaseX, releaseY, true);
    await mouse("mouseReleased", releaseX, releaseY, false);
    await frames();
    await undo(fanout, "cos(uv.x)");
    assert.deepEqual(await cards(), unchanged[1]);
    console.log("SHADER_GRAPH_PALETTE_REFRESH passed starting a drag from a row pressed before a refresh");
    await click("#close-palette");
    await click("#fit");
    console.log("SHADER_GRAPH_WIRE_DROP passed palette and canvas drops, branch isolation, stable viewport and no source edits");
    await undo(baseline, "cos(y)");
    await checkChannel("y", cosine);
    await drag(uv + " .source[data-handleid=y]", helper + " .target");
    await waitFor(() => wave.getText() === baseline.replace("signalA(x)", "signalA(uv.y)") && contains(view, "signalA(uv.y)"), "rewire only the helper input");
    await frames();
    await checkChannel("y", helper);
    await undo(baseline, "signalA(x)");
    await checkChannel("x", helper);
    console.log("SHADER_GRAPH_UV passed UV fan-out, exact input edits, visible paths, geometry and undo");
    // Probe an existing value, then replace it with a draft output. The
    // preview must keep the selected channel when the draft is committed.
    let probeVersion = wave.version;
    await click(cosine + " .preview-code");
    await click("#fit");
    const probe = ".code-card";
    const snippet = text => wait("document.querySelector('.code-card pre')?.textContent === "
      + JSON.stringify(text), "preview " + text);
    await drag(uv + " .source[data-handleid=x]", probe + " .target");
    await snippet("uv.x");
    await click(cosine + " strong");
    await snippet("uv.x");
    assert.equal(wave.version, probeVersion);
    await drag(probe + " .source", cosine + " .target");
    await waitFor(() => wave.getText() === baseline.replace("cos(y)", "cos(uv.x)"), "pass through exactly the UV X channel");
    await snippet("uv.x");
    await wait("document.querySelectorAll('.react-flow__edge.preview-out').length === 2", "show X fan-out through preview");
    await undo(baseline, "cos(y)");
    await snippet("uv.x");
    probeVersion = wave.version;
    await click("#show-palette");
    const loveGroup = '[data-category="LÖVE Inputs"]';
    await wait("!!document.querySelector(" + JSON.stringify(loveGroup) + ")", "automatic LÖVE input group");
    await screenshot("love-palette");
    await click("#search-nodes");
    await browser.send("Input.insertText", { text: "love_ScreenSize" });
    await wait("!!document.querySelector('[data-item=screenSize]')", "search by GLSL uniform");
    await click(loveGroup + " [data-item=screenSize]");
    await waitFor(() => contains(view, "Screen Size"), "screen size draft");
    if (!await run("return document.querySelector('#palette').hidden")) await click("#close-palette");
    await click("#fit");
    assert.equal(wave.getText(), baseline);
    await point(uv + " .source[data-handleid=x]");
    await click(probe + " .target");
    await wait("!!document.querySelector('#wire-menu[open] input')", "preview connection menu");
    await browser.send("Input.insertText", { text: "Disconnect preview" });
    await click("#wire-menu section button");
    await wait("!document.querySelector('.code-card .source.connectable')", "preview output waits for a new input");
    await drag(".draft .source[data-handleid=width]", probe + " .target");
    await snippet("love_ScreenSize.x");
    assert.equal(wave.version, probeVersion, "tapping a wire must not edit the document");
    await wait("!!document.querySelector('.code-card .source.connectable[data-glsl=float]')", "typed preview output");
    await drag(probe + " .source", cosine + " .target");
    const width = baseline.replace("cos(y)", "cos(love_ScreenSize.x)");
    await waitFor(() => wave.getText() === width && contains(view, "love_ScreenSize.x"), "LÖVE width without an extern");
    await click("#fit");
    const screen = '.node[data-label="love_ScreenSize.x"]';
    await snippet("love_ScreenSize.x");
    await wait("!!document.querySelector('.react-flow__edge.preview-wire')", "preview stays wired after commit");
    await wait("!!document.querySelector('.react-flow__edge.preview-out path.react-flow__edge-path')", "paint the outgoing preview wire");
    await screenshot("code-preview");
    await click(probe + " [aria-label='Remove preview']");
    assert.equal(wave.getText(), width);
    assert.equal(wave.version, probeVersion + 1, "one edit for the downstream connection only");
    await click("#fit");
    console.log("SHADER_GRAPH_PROBE passed UV tap, draft channel, pass-through, exact edit and removal");
    await drag(screen + " .source[data-handleid=height]", helper + " .target");
    const both = width.replace("signalA(x)", "signalA(love_ScreenSize.y)");
    await waitFor(() => wave.getText() === both && contains(view, "love_ScreenSize.y"), "reuse screen height on another port");
    await frames();
    assert(await run(`
      const cards = [...document.querySelectorAll(".node")].filter(n => n.querySelector("strong")?.textContent === "Screen Size");
      return cards.length === 1 && cards[0].querySelectorAll(".source.connectable").length === 4
        && document.querySelectorAll(".react-flow__edge.engine").length === 2;
    `), "one Screen Size card shares both dimensions");
    await screenshot("love-size");
    if (process.env.TUA_TEST_CONNECTIONS) await fs.writeFile(process.env.TUA_TEST_CONNECTIONS + "-love.glsl", both);
    await undo(width, "signalA(x)");
    await undo(baseline, "cos(y)");
    await click("#fit");
    console.log("SHADER_GRAPH_LOVE_INPUTS passed palette search, Width and Height wiring, shared card and exact undo");
    const before = await add(cosine, "Angle", "x");
    await screenshot("before");
    // An abandoned wire should leave the draft and the document untouched.
    const output = '.draft .source[data-handleid=x]';
    const [x, y] = await point(output);
    await press(x, y);
    await mouse("mouseMoved", x + 18, y + 6, true);
    await frames();
    await mouse("mouseReleased", x + 18, y + 6, false);
    await wait("!!document.querySelector('" + picker + "')", "a loose draft output opens the same picker");
    await key("Escape", 27);
    await wait("!document.querySelector('#wire-menu[open]')", "return to the original draft");
    assert.equal(await run("return document.querySelectorAll('.draft').length"), 1);
    assert.equal(wave.getText(), baseline);
    assert.deepEqual(await geometry(cosine, ".draft"), before);
    const connected = baseline.replace("float b = cos(y);", "vec2 tuaWire1 = vec2(0.0);\r\n    float b = cos(tuaWire1.x);");
    await drag(output, cosine + " .target");
    await verify(cosine, "Angle", "x", before, connected);
    await screenshot("after");
    await drag(split + " .source[data-handleid=y]", cosine + " .target");
    const swapped = connected.replace("tuaWire1.x", "tuaWire1.y");
    await verify(cosine, "Angle", "y", before, swapped);
    await undo(connected, "cos(tuaWire1.x)");
    await undo(baseline, "cos(y)");
    await undo(connected, "cos(tuaWire1.x)", "redo");
    await undo(baseline, "cos(y)");

    const local = '.node[data-kind=local_declaration][data-label^="float y ="]';
    await click("#fit");
    await click(uv + " .aliases");
    await wait("!!document.querySelector(" + JSON.stringify(local) + ")", "show authored locals");
    await click("#fit");
    await checkChannel("y", local);
    await screenshot("locals");
    await drag(local + " .source.connectable", helper + " .target");
    await waitFor(() => wave.getText() === baseline.replace("signalA(x)", "signalA(y)") && contains(view, "signalA(y)"), "expanded local reuses its name");
    await undo(baseline, "signalA(x)");
    const declaration = await add(local, "In", "x");
    await drag('.draft .source[data-handleid=x]', local + " .target.connectable");
    await verify(local, "In", "x", declaration, baseline.replace("float y = uv.y;",
      "vec2 tuaWire1 = vec2(0.0);\r\n    float y = tuaWire1.x;"));
    await screenshot("in");
    await undo(baseline, "float y = uv.y;");
    await click(uv + " .aliases");
    await checkChannel("y", cosine);

    await vscode.commands.executeCommand("vscode.setEditorLayout", layout);
    await frames();
    await click("#fit");
    const narrow = await add(helper, "v", "y");
    await drag('.draft .source[data-handleid=y]', helper + " .target");
    await verify(helper, "v", "y", narrow, baseline.replace("float a = signalA(x);",
      "vec2 tuaWire1 = vec2(0.0);\r\n    float a = signalA(tuaWire1.y);"));
    await screenshot("narrow");
    await undo(baseline, "signalA(x)");
    // Reproduce the overview audit at wide, stacked and tight split widths.
    // Even when the two endpoints cannot fit, the focused port menu must work.
    const widths = [];
    for (const size of [0.64, 0.46, 0.34, 0.253]) {
      await vscode.commands.executeCommand("vscode.setEditorLayout", {
        orientation: 0, groups: [{ size: 1 - size }, { size }],
      });
      await frames();
      if (await run("return document.querySelector('#palette').hidden")) await click("#show-palette");
      await run("document.querySelector('[data-builtin=Cosine]').click()");
      await click("#fit");
      await wait("!document.querySelector('#focus-selection').hidden", "readable action in overview");
      const beforeFocus = await run(`
        return [innerWidth, document.querySelector("#graph").clientWidth];
      `);
      widths.push(beforeFocus);
      await click("#trace-next");
      await click("#frame-branch");
      await wait("!document.querySelector('#restore-view').hidden", "framed controls available");
      assert(await run(`
        const graph = document.querySelector("#graph").getBoundingClientRect();
        return ["#graph-tools", "#view-actions", "#trace-detail"].every(selector => {
          const bounds = document.querySelector(selector).getBoundingClientRect();
          return bounds.left >= graph.left && bounds.right <= graph.right;
        });
      `), "canvas tools stay inside the graph at " + beforeFocus[0]);
      if (beforeFocus[1] < 200) await screenshot("frame-narrow");
      await click("#collapse-all");
      await click("#expand-all");
      await click("#close-palette");
      await wait("document.querySelector('#palette').hidden", "palette closes with Restore view visible");
      await click("#show-palette");
      await click("#restore-view");
      await click("#focus-selection");
      await wait("document.querySelector('#zoom-reset').textContent === '100%'", "focus at editing scale");
      await frames();
      assert.equal(await run("return document.querySelector('#palette').hidden"), beforeFocus[1] < 300);
      assert(await run(`
        const card = document.querySelector('[data-builtin=Cosine][aria-pressed=true]');
        const graph = document.querySelector('#graph').getBoundingClientRect();
        const rect = card?.getBoundingClientRect();
        return rect && Math.abs(rect.left + rect.width / 2 - graph.left - graph.width / 2) < 2
          && card.querySelector('.target').getBoundingClientRect().width >= 14
          && document.activeElement === card;
      `), "center the selected card with a keyboard focus and a full-size handle");
      await click(cosine + " .target");
      await browser.send("Input.insertText", { text: "Connect · " });
      const row = await run(`
        return [...document.querySelectorAll("#wire-menu section button")]
          .findIndex(item => item.textContent.endsWith(" · X"));
      `);
      assert(row >= 0, "UV X is offered for Cosine");
      await click("#wire-menu section button:nth-of-type(" + (row + 1) + ")");
      await waitFor(() => wave.getText() === baseline.replace("cos(y)", "cos(uv.x)"), "connect from focused port");
      await undo(baseline, "cos(y)");
    }
    console.log("SHADER_GRAPH_OVERVIEW passed Fit, focus, UV X connection and undo", JSON.stringify(widths));
    if (!await run("return document.querySelector('#palette').hidden")) await click("#close-palette");
    await click("#close-inspector");
    await undo(original.toString(), "0.01");
    assert(!wave.isDirty);
    console.log("SHADER_GRAPH_POINTER passed Inspector X and Y, geometry, visible paths, reconnect, narrow helper, shared undo and redo");
  } catch (error) {
    await screenshot("failure");
    console.log("SHADER_POINTER_FAILURE", await inspect(), wave.getText().slice(-180));
    throw error;
  } finally {
    browser.dispose();
    await vscode.commands.executeCommand("vscode.setEditorLayout", layout);
  }
}

module.exports = exerciseInspectorWiring;
module.exports.pointerTools = pointerTools;

module.exports.parameters = async function exerciseParameters(view, wave, original, { replace, contains }) {
  const { browser, run, wait, frames, screenshot, click, paletteDrop } = await pointerTools(view);
  const layout = await vscode.commands.executeCommand("vscode.getEditorLayout");
  const shader = [
    "extern number time;",
    "vec4 effect(vec4 color, Image texture, vec2 texture_coords, vec2 screen_coords)",
    "{",
    "    return color;",
    "}",
  ].join("\r\n");
  const rows = () => run(`return [...document.querySelectorAll('[data-category="Shader Parameters"] [data-binding]')]
    .map(row => [row.dataset.binding, row.querySelector(".palette-glyph").textContent]);`);
  async function drop(name, selector) {
    if (await run("return document.querySelector('#palette').hidden")) await click("#show-palette");
    await paletteDrop('[data-binding="' + name + '"][data-item]', ".react-flow__pane");
    await wait("!!document.querySelector(" + JSON.stringify(selector + '[aria-pressed=true] .source.connectable') + ")", "place " + name);
    await frames();
    assert.equal(await run("return document.querySelectorAll(" + JSON.stringify(selector) + ").length"), 1);
  }
  try {
    await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("notifications.clearAll");
    await vscode.commands.executeCommand("vscode.setEditorLayout", { orientation: 0, groups: [{ size: 0.24 }, { size: 0.76 }] });
    await replace(wave, original.toString(), shader);
    await waitFor(() => contains(view, "return color;"), "minimal effect");
    if (await run("return document.querySelector('#inspector').hidden")) await click("#details");
    if (await run("return document.querySelector('#palette').hidden")) await click("#show-palette");
    await run(`
      const search = document.querySelector("#search-nodes");
      search.value = "";
      search.dispatchEvent(new Event("input"));
      document.querySelector('[data-filter=nodes]').click();
    `);
    await click("#fit");
    assert.deepEqual(await rows(), [["color", "vec4"], ["texture", "Image"], ["texture_coords", "vec2"],
      ["screen_coords", "vec2"], ["time", "number"]]);
    const output = ".node[data-boundary=pixel] .target.connectable";
    const binding = name => '[data-item][data-binding="' + name + '"]';
    const sample = shader.replace("return color;", "return Texel(texture, texture_coords);");
    const previous = wave.version;
    await paletteDrop(binding("time"), output, false);
    assert.equal(wave.version, previous, "a scalar cannot replace the fragment color");
    await paletteDrop("[data-item=sampleTexture]", output);
    await waitFor(() => wave.getText() === sample && contains(view, "Texel(texture, texture_coords)"), "sample into fragment color");
    await click("#fit");
    await paletteDrop(binding("screen_coords"), '.node[data-builtin=Texel] .target[data-glsl=vec2]');
    const screen = sample.replace("Texel(texture, texture_coords)", "Texel(texture, screen_coords)");
    await waitFor(() => wave.getText() === screen && contains(view, "Texel(texture, screen_coords)"), "change only UV");
    await screenshot("input-drop");
    await textHistory(wave);
    await waitFor(() => wave.getText() === sample && contains(view, "Texel(texture, texture_coords)"), "undo one socket change");
    await textHistory(wave);
    await waitFor(() => wave.getText() === shader && contains(view, "return color;"), "undo sample");
    await click("#fit");
    await paletteDrop("[data-item=sampleTexture]", ".react-flow__pane");
    await wait("!!document.querySelector('.draft .target[data-glsl=Image]')", "place a Sample Texture draft");
    if (await run("return document.querySelector('#palette').hidden")) await click("#show-palette");
    await click("#fit");
    const draftVersion = wave.version;
    await paletteDrop(binding("texture"), ".draft .target[data-glsl=Image]");
    await wait(`!!document.querySelector('.node[data-label="Image texture"] .source')`, "reveal hidden texture");
    await click("#fit");
    await paletteDrop(binding("texture_coords"), ".draft .target[data-glsl=vec2]");
    await wait("document.querySelectorAll('.draft .unlink').length === 2", "connect both sample inputs");
    await click("#fit");
    await screenshot("draft-input");
    assert.equal(wave.version, draftVersion);
    assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
    await click(".draft [aria-label='Discard draft']");
    await wait("!document.querySelector('.draft')", "discard sample");
    await click("#fit");
    await paletteDrop("[data-item=preview]", ".react-flow__pane");
    await wait("!!document.querySelector('.code-card .target')", "place preview");
    await click("#fit");
    await paletteDrop(binding("texture"), ".code-card .target");
    await wait("document.querySelector('.code-card pre')?.textContent === 'texture'", "preview a hidden input");
    await click("#fit");
    await paletteDrop("[data-item=screenSize]", ".code-card .target");
    await wait("!!document.querySelector('#wire-menu[open] section button')", "choose Screen Size channel");
    await click("#wire-menu section button");
    await wait("document.querySelector('.code-card pre')?.textContent === 'love_ScreenSize.x'", "preview Width");
    await click("#fit");
    await click(".code-card [aria-label='Remove preview']");
    await click(".draft [aria-label='Discard draft']");
    await wait("!document.querySelector('.draft, .code-card')", "clear preview");
    assert.equal(wave.version, draftVersion, "preview drops leave GLSL untouched");
    await click("#fit");
    console.log("SHADER_GRAPH_INPUT_DROP passed direct sample, parameter replacement, draft inputs, incompatible type and undo");
    const version = wave.version;
    await drop("screen_coords", '.node[data-label="vec2 screen_coords"]');
    await drop("texture", '.node[data-label="Image texture"]');
    await drop("time", '.node[data-uniform="time"]');
    await click("#fit");
    await drop("color", '.node[data-label="vec4 color"]');
    assert.equal(wave.version, version, "placement is layout only");
    assert.equal(wave.getText(), shader);
    await wait("!!document.querySelector('.react-flow__edge.coordinate')", "existing color wire follows its declaration");
    await click("#fit");
    assert(await run(`
      const boxes = [...document.querySelectorAll(".node")].map(node => node.getBoundingClientRect());
      return boxes.every((a, i) => boxes.slice(i + 1).every(b =>
        a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top));
    `), "parameter drops leave each socket accessible");
    await screenshot("parameters");
    // Start a parameter drag, rename the parameter in GLSL, then release.
    await run(`${palettePointer}
      const row = document.querySelector('[data-item][data-binding=time]');
      window.staleParameter = row;
      window.staleDrop = blankCanvas(0.6, 0.5);
      const start = row.getBoundingClientRect();
      palettePointer(row, "pointerdown", [start.left + 6, start.top + 6]);
      palettePointer(row, "pointermove", window.staleDrop);
    `);
    await replace(wave, "number time", "number elapsed");
    await wait("!!document.querySelector('[data-item][data-binding=elapsed]')", "unsaved extern rename");
    assert(!(await rows()).some(([name]) => name === "time"));
    await run(`${palettePointer}
      palettePointer(window.staleParameter, "pointerup", window.staleDrop);
      delete window.staleParameter;
      delete window.staleDrop;
    `);
    await replace(wave, "return color;", "return vec4(0.5);");
    await waitFor(() => contains(view, "vec4(0.5)"), "editable scalar after rename");
    const scalar = '.node[data-label="vec4(0.5)"] .target[data-glsl=float]';
    const originalScalar = wave.getText();
    const connected = originalScalar.replace("vec4(0.5)", "vec4(elapsed)");
    await click("#fit");
    await paletteDrop(binding("elapsed"), scalar);
    await waitFor(() => wave.getText() === connected && contains(view, "vec4(elapsed)"), "extern replaces one scalar");
    await click("#fit");
    const sine = connected.replace("vec4(elapsed)", "vec4(sin(elapsed))");
    await paletteDrop("[data-item=sin]", '.node[data-label="vec4(elapsed)"] .target[data-glsl=float]');
    await waitFor(() => wave.getText() === sine && contains(view, "sin(elapsed)"), "preserve operand under Sine");
    await click("#fit");
    for (let i = 0; i < 8 && !await run("return document.querySelector('#graph').classList.contains('overview')"); i++) {
      await click("#zoom-out");
      await frames();
    }
    await wait("!!document.querySelector('#graph.overview')", "use a port label at overview zoom");
    await paletteDrop(binding("screen_coords"), '.node[data-label="sin(elapsed)"] .port span');
    await wait("!!document.querySelector('#wire-menu[open] section button')", "choose a coordinate");
    assert.equal(wave.getText(), sine, "no edit before choosing an output");
    assert.deepEqual(await run("return [...document.querySelectorAll('#wire-menu section button')].map(b => b.textContent)"),
      ["X · float", "Y · float"]);
    await click("#wire-menu section button");
    const channel = sine.replace("sin(elapsed)", "sin(screen_coords.x)");
    await waitFor(() => wave.getText() === channel && contains(view, "sin(screen_coords.x)"), "choose X on a scalar input");
    await screenshot("choose-channel");
    for (const text of [sine, connected, originalScalar]) {
      await textHistory(wave);
      await waitFor(() => wave.getText() === text, "undo one palette drop");
    }
    await waitFor(() => contains(view, "vec4(0.5)"), "restore scalar after palette edits");
    console.log("SHADER_GRAPH_INPUT_CHANNEL passed extern, Sine, X/Y selection, input label and independent undo");
    await run(`
      const search = document.querySelector("#search-nodes");
      search.value = "extern elapsed";
      search.dispatchEvent(new Event("input"));
      search.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    `);
    await wait("!!document.querySelector('.node[data-uniform=elapsed][aria-pressed=true]')", "search and place renamed extern by keyboard");
    await run(`
      document.querySelector(".node[data-uniform=elapsed] .source").dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      [...document.querySelectorAll("#wire-menu section button")].find(b => b.textContent.startsWith("Connect · ")).click();
    `);
    await waitFor(() => wave.getText().includes("return vec4(elapsed);"), "wire the existing extern");
    assert.equal(wave.getText(), shader.replace("time", "elapsed").replace("return color;", "return vec4(elapsed);"));
    await run(`
      document.querySelector("[data-filter=all]").click();
      document.querySelector("#search-nodes").value = "";
      document.querySelector("#close-palette").click();
      document.querySelector("#close-inspector").click();
    `);
    for (let i = 0; i < 4; i++) await textHistory(wave);
    await waitFor(() => !wave.isDirty && contains(view, "0.01"), "restore original after parameter edits");
    assert.equal(wave.getText(), original.toString());
    console.log("SHADER_GRAPH_PARAMETERS passed named sockets, native drops, shared extern, rename, keyboard connection and undo");
  } catch (error) {
    await screenshot("parameter-failure");
    console.log("SHADER_PARAMETER_FAILURE", await rows(), await run("return document.querySelector('#status').textContent"), wave.getText().slice(-180));
    throw error;
  } finally {
    browser.dispose();
    await vscode.commands.executeCommand("vscode.setEditorLayout", layout);
  }
};
