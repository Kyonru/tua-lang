"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueGraphEdit(mainPath) {
  const sourcePath = path.join(path.dirname(mainPath), "graph-authoring.tdialogue");
  const castPath = path.join(path.dirname(mainPath), "graph_cast.tua");
  const source = '@dialogue 1\n@text rich\n@document graph.test\n@characters Cast "graph_cast"\n[start]\n// @id graph.hello\nCast.Guide: Hello. (end)\n[unused]\n// @id graph.bye\n: Goodbye. (end)\n';
  fs.writeFileSync(sourcePath, source);
  fs.writeFileSync(castPath, 'return { Guide = { name = "Mara", color = "#a874aa", font = "guide.ttf" } }\n');
  fs.copyFileSync(path.resolve(__dirname, "../../../../../examples/dialogue/showcase/src/assets/fonts/lora.ttf"), path.join(path.dirname(mainPath), "guide.ttf"));
  const document = await vscode.workspace.openTextDocument(sourcePath);
  const cast = await vscode.workspace.openTextDocument(castPath);
  await vscode.workspace.getConfiguration("tua").update("preview.enabled", true, vscode.ConfigurationTarget.Workspace);
  await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("tua.previewDialogue");
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  let webview = await previewContext(port, "Dialogue Preview");
  let context = webview.context;
  const evalView = expression => webview.browser.evaluate(expression, context);
  const click = selector => evalView(`document.querySelector(${JSON.stringify(selector)}).click()`);
  const set = (selector, value) => evalView(`(() => { const input = document.querySelector(${JSON.stringify(selector)}); input.value = ${JSON.stringify(value)}; input.dispatchEvent(new Event("input", { bubbles: true })); input.dispatchEvent(new Event("change", { bubbles: true })); })()`);
  const wait = (predicate, label) => waitFor(async () => {
    try {
      context = await webview.browser.documentContext("Dialogue Preview");
      return await evalView(predicate);
    } catch { return false; }
  }, label, 15000);
  const openTools = async () => {
    // A changed source can replace the webview's execution context. Select
    // Flow in the currently displayed document while waiting for its cards.
    await wait(`(() => {
      const flow = document.getElementById("flow-pane");
      if (flow?.hidden) document.getElementById("expand-dialogue")?.click();
      return document.querySelectorAll(".dialogue-node").length >= 2 &&
        document.querySelector(".workspace-header")?.dataset.documentVersion === ${JSON.stringify(String(document.version))};
    })()`, "dialogue graph cards").catch(async error => {
      const details = await evalView(`({ version: document.querySelector(".workspace-header")?.dataset.documentVersion, nodes: document.querySelectorAll(".dialogue-node").length, map: document.getElementById("dialogue-graph")?.textContent })`);
      throw new Error(error.message + ": " + JSON.stringify(details) + "; " + JSON.stringify(webview.browser.errors));
    });
    await evalView('if (document.getElementById("dialogue-panel").hidden) document.getElementById("graph-toggle-tools").click()');
  };
  async function capture(name) {
    const dir = process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS;
    if (!dir) return;
    fs.mkdirSync(dir, { recursive: true });
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = await BrowserSession.connect(targets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      await vscode.commands.executeCommand("notifications.clearAll");
      const shot = await page.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(dir, name), Buffer.from(shot.data, "base64"));
    } finally { page.dispose(); }
  }
  async function proposal(kind, fields) {
    await openTools();
    await click('[data-graph-tab="source"]');
    await set("#graph-operation", kind);
    for (const [name, value] of Object.entries(fields)) await set("#graph-" + name, value);
    await click("#graph-propose");
    await wait('!document.getElementById("graph-proposal").hidden', `${kind} source proposal`);
    return evalView('document.getElementById("graph-after").textContent');
  }
  try {
    await openTools();
    assert.equal(await evalView('document.querySelector(".node-excerpt strong").style.getPropertyValue("--speaker-accent")'), "#a874aa");
    await wait('!!document.querySelector(".node-excerpt .dialogue-font-0")', "shared character font visible without project config");
    await wait('document.fonts.load("12px dialogue-font-0").then(fonts => fonts.length > 0 && fonts.every(font => font.status === "loaded"))', "shared character font loaded");
    await click('[data-graph-tab="layout"]');
    await set("#graph-group", "Harbor");
    await set("#graph-color", "#467da8");
    await click("#graph-save-decoration");
    await wait('document.querySelector(".dialogue-graph-group")?.textContent === "Harbor"', "named graph group");
    assert.equal(document.getText(), source);
    // Exercise a real React Flow pointer drag through the workbench.
    await click("#flow-reader");
    await click("#dialogue-zoom-fit");
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = await BrowserSession.connect(targets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      await page.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      await webview.browser.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      const position = () => evalView('document.querySelector(".react-flow__node-dialogue").style.transform');
      await evalView("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
      const initial = await position();
      const origin = await page.evaluate(`(() => {
        const frame = [...document.querySelectorAll("iframe")].find(frame => frame.src.startsWith("vscode-webview:") && frame.clientWidth);
        const box = frame.getBoundingClientRect(); return [box.x, box.y];
      })()`);
      const point = await evalView(`(() => {
        const box = document.querySelector(".dialogue-node .node-excerpts").getBoundingClientRect();
        return [box.left + box.width / 2, box.top + box.height / 2];
      })()`);
      const [x, y] = [origin[0] + point[0], origin[1] + point[1]];
      const mouse = (type, dx, dy, pressed) => page.send("Input.dispatchMouseEvent", {
        type, x: x + dx, y: y + dy, button: "left", buttons: pressed ? 1 : 0, clickCount: type === "mouseMoved" ? 0 : 1,
      });
      await mouse("mouseMoved", 0, 0, false);
      await mouse("mousePressed", 0, 0, true);
      await mouse("mouseMoved", 24, 20, true);
      await evalView("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
      await mouse("mouseMoved", 58, 44, true);
      await mouse("mouseReleased", 58, 44, false);
      await waitFor(async () => (await position()) !== initial &&
        !await evalView('!!document.querySelector(".react-flow__node.dragging")'), "completed section drag");
      await evalView("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
      const moved = await position();
      assert.equal(document.getText(), source);
      const tab = vscode.window.tabGroups.all.flatMap(group => group.tabs).find(tab => tab.input instanceof vscode.TabInputWebview && tab.input.viewType.endsWith("tuaDialoguePreview"));
      await vscode.window.tabGroups.close(tab);
      webview.browser.dispose();
      await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
      await vscode.commands.executeCommand("tua.previewDialogue");
      webview = await previewContext(port, "Dialogue Preview");
      context = webview.context;
      await openTools();
      await waitFor(async () => await position() === moved, "dragged position survives reopening");
      await wait('document.querySelector(".dialogue-graph-group")?.textContent === "Harbor"', "group survives reopening");
    } finally {
      page.dispose();
    }

    assert.match(await proposal("addSection", { label: "dock", text: "Welcome to the dock." }), /\[dock\]/);
    assert.equal(document.getText(), source);
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("[dock]"), "section source edit applied");
    await openTools();
    assert.match(await proposal("addChoice", { target: "dock", text: "Go to the dock" }), /\[target:dock\]/);
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("-> Go to the dock"), "choice source edit applied");
    await openTools();
    const added = document.getText();
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => !document.getText().includes("-> Go to the dock"), "normal document undo");
    await vscode.commands.executeCommand("redo");
    await waitFor(() => document.getText() === added, "normal document redo");
    await openTools();
    await click("#flow-reader");
    await click("#dialogue-zoom-fit");
    await wait('document.querySelector(".dialogue-edge") !== null', "connector badge");
    const originalRoute = await evalView('document.querySelector(".dialogue-route-path").getAttribute("d")');
    const edgeTargets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const edgePage = await BrowserSession.connect(edgeTargets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      await edgePage.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      await webview.browser.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      await evalView("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
      const origin = await edgePage.evaluate(`(() => {
        const frame = [...document.querySelectorAll("iframe")].find(frame => frame.src.startsWith("vscode-webview:") && frame.clientWidth);
        const box = frame.getBoundingClientRect(); return [box.x, box.y];
      })()`);
      const position = await evalView(`(() => {
        const wire = document.querySelector(".dialogue-route-hit");
        const matrix = wire.getScreenCTM();
        for (const fraction of [0.2, 0.4, 0.6, 0.8]) {
          const point = wire.getPointAtLength(wire.getTotalLength() * fraction).matrixTransform(matrix);
          if (document.elementFromPoint(point.x, point.y) === wire) return [point.x, point.y];
        }
        throw new Error("No visible connector segment to drag");
      })()`);
      const [x, y] = [origin[0] + position[0], origin[1] + position[1]];
      const mouse = (type, dx, dy, pressed) => edgePage.send("Input.dispatchMouseEvent", {
        type, x: x + dx, y: y + dy, button: "left", buttons: pressed ? 1 : 0, clickCount: type === "mouseMoved" ? 0 : 1,
      });
      await mouse("mouseMoved", 0, 0, false);
      await mouse("mousePressed", 0, 0, true);
      await mouse("mouseMoved", 14, 16, true);
      await evalView("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
      await mouse("mouseMoved", 38, 42, true);
      await mouse("mouseReleased", 38, 42, false);
      await wait('!document.getElementById("dialogue-reset-route").disabled', "dragged connector persisted");
      const movedRoute = await evalView('document.querySelector(".dialogue-route-path").getAttribute("d")');
      assert.notEqual(movedRoute, originalRoute);
      assert.equal(document.getText(), added, "connector drag does not edit source");
      const tab = vscode.window.tabGroups.all.flatMap(group => group.tabs).find(tab => tab.input instanceof vscode.TabInputWebview && tab.input.viewType.endsWith("tuaDialoguePreview"));
      await vscode.window.tabGroups.close(tab);
      webview.browser.dispose();
      await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
      await vscode.commands.executeCommand("tua.previewDialogue");
      webview = await previewContext(port, "Dialogue Preview");
      context = webview.context;
      await openTools();
      assert.equal(await evalView('document.querySelector(".dialogue-route-path").getAttribute("d")'), movedRoute, "manual connector survives reopening");
      await click(".dialogue-edge");
      await click("#dialogue-reset-route");
      await wait(`document.querySelector(".dialogue-route-path")?.getAttribute("d") === ${JSON.stringify(originalRoute)}`, "connector reset restores its route");
      assert.equal(document.getText(), added);
      // The destination badge is a separate interaction from the numbered
      // bend controls: it can reconnect an existing authored choice.
      await evalView('document.querySelector(".dialogue-route-grip[data-bend=source]").dispatchEvent(new KeyboardEvent("keydown", {key:"ArrowRight", bubbles:true}))');
      await wait('!document.getElementById("dialogue-reset-route").disabled', "manual route before reconnect");
      await evalView('if (!document.getElementById("dialogue-panel").hidden) document.getElementById("flow-reader").click()');
      await click("#dialogue-zoom-fit");
      await evalView("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
      const frame = await edgePage.evaluate(`(() => {
        const frame = [...document.querySelectorAll("iframe")].find(frame => frame.src.startsWith("vscode-webview:") && frame.clientWidth);
        const box = frame.getBoundingClientRect();
        return [box.x, box.y];
      })()`);
      const centers = await evalView(`(() => {
        const point = element => {
          const box = element.getBoundingClientRect();
          return [box.x + box.width / 2, box.y + box.height / 2];
        };
        const destination = document.querySelector(".dialogue-route-destination");
        const unused = [...document.querySelectorAll(".dialogue-node")].find(node => node.title === "unused");
        const canvas = document.getElementById("dialogue-graph-scroll").getBoundingClientRect();
        return [point(destination), point(unused), [canvas.left + 3, canvas.top + 3]];
      })()`);
      const from = centers[0].map((value, index) => value + frame[index]);
      const to = centers[1].map((value, index) => value + frame[index]);
      const empty = centers[2].map((value, index) => value + frame[index]);
      const drag = (type, point, pressed) => edgePage.send("Input.dispatchMouseEvent", {
        type, x: point[0], y: point[1], button: "left", buttons: pressed ? 1 : 0, clickCount: type === "mouseMoved" ? 0 : 1,
      });
      await drag("mouseMoved", from, false);
      await drag("mousePressed", from, true);
      await drag("mouseMoved", empty, true);
      await drag("mouseReleased", empty, false);
      assert.equal(await evalView('document.getElementById("graph-proposal").hidden'), true, "dropping on canvas cancels reconnect");
      assert.equal(document.getText(), added);
      await drag("mouseMoved", from, false);
      await drag("mousePressed", from, true);
      await drag("mouseMoved", to, true);
      await waitFor(() => evalView('document.querySelector(".dialogue-reconnect-target .dialogue-node")?.title === "unused"'), "reconnection drop target highlighted");
      await drag("mouseReleased", to, false);
      await wait('!document.getElementById("graph-proposal").hidden', "reconnect destination source proposal");
      assert.equal(await evalView('document.getElementById("graph-target").value'), "unused");
      assert.match(await evalView('document.getElementById("graph-after").textContent'), /unused/);
      assert.equal(document.getText(), added, "destination drag waits for source review");
      await click("#graph-apply");
      const reconnected = added.replace("[target:dock]", "[target:unused]");
      await waitFor(() => document.getText() === reconnected, "destination changed with choice identity and prose preserved");
      await openTools();
      await click(".dialogue-edge");
      assert.equal(await evalView('document.getElementById("dialogue-reset-route").disabled'), true, "redirected route uses automatic routing");
      await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
      await vscode.commands.executeCommand("undo");
      await waitFor(() => document.getText() === added, "undo destination reconnect");
    } finally {
      edgePage.dispose();
    }
    await openTools();
    await click('[data-graph-tab="character"]');
    await set("#section-picker", "0");
    await wait('!document.getElementById("graph-character-tools").hidden && !document.getElementById("graph-apply-character-color").disabled && document.getElementById("graph-character").value === "Cast.Guide"', "editable character color control");
    await set("#graph-character-color", "#3478bc");
    await click("#graph-apply-character-color");
    await waitFor(() => cast.getText().includes("#3478bc"), "character color source edit").catch(async error => {
      context = await webview.browser.documentContext("Dialogue Preview");
      throw new Error(error.message + ": " + await evalView('document.getElementById("graph-character-status")?.textContent'));
    });
    await wait('document.querySelector(".node-excerpt strong")?.style.getPropertyValue("--speaker-accent") === "#3478bc"', "color refreshed on graph");
    const colorTargets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const colorPage = await BrowserSession.connect(colorTargets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      const sourceEditor = await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
      const speaker = document.positionAt(document.getText().indexOf("Cast.Guide"));
      sourceEditor.revealRange(new vscode.Range(speaker, speaker), vscode.TextEditorRevealType.InCenter);
      // Monaco can split a speaker across multiple grammar tokens, and renders
      // its border decoration in a separate overlay. Measure the text range
      // itself so the check is independent of how the host splits its spans.
      await waitFor(() => colorPage.evaluate(`(() => {
        const name = "Cast.Guide";
        for (const line of document.querySelectorAll(".view-line")) {
          const start = line.textContent.indexOf(name);
          if (start < 0 || line.getBoundingClientRect().width === 0) continue;
          const range = document.createRange();
          const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
          let offset = 0;
          let hasStart = false;
          while (walker.nextNode()) {
            const node = walker.currentNode;
            const end = offset + node.length;
            if (!hasStart && start < end) {
              range.setStart(node, start - offset);
              hasStart = true;
            }
            if (hasStart && start + name.length <= end) {
              range.setEnd(node, start + name.length - offset);
              break;
            }
            offset = end;
          }
          const token = range.getBoundingClientRect();
          if ([...line.closest(".monaco-editor").querySelectorAll("*")].some(element => {
            const style = getComputedStyle(element);
            if (style.borderBottomColor !== "rgb(52, 120, 188)" || parseFloat(style.borderBottomWidth) < 1) return false;
            const box = element.getBoundingClientRect();
            return box.width > 0 && box.left < token.right && box.right > token.left &&
              box.top < token.bottom && box.bottom > token.top;
          })) return true;
        }
        return false;
      })()`), "authored character color in dialogue source highlighting", 15000);
    } finally {
      colorPage.dispose();
    }
    await openTools();
    await click('[data-graph-tab="layout"]');
    await click("#graph-reset-layout");
    await wait('document.querySelector(".dialogue-graph-group")?.textContent === "Harbor"', "automatic layout keeps group");
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    await wait('document.querySelectorAll(".writing-line").length > 0', "visual writing rows");
    const section = await evalView('document.getElementById("graph-selected").textContent');
    const beforeWriting = document.getText();
    await click("#writing-new-line");
    await set("#writing-speaker", "Cast.Guide");
    await set("#writing-text", "A new spoken line.");
    await click("#writing-insert");
    await wait('!document.getElementById("graph-proposal").hidden', "visual line insertion proposal");
    assert.match(await evalView('document.getElementById("graph-after").textContent'), /Cast.Guide: A new spoken line\./);
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("Cast.Guide: A new spoken line."), "applied visual insertion");
    await openTools();
    await click('[data-graph-tab="write"]');
    await wait('document.querySelector("textarea[aria-label=\'Dialogue line 1\']")?.value === "A new spoken line."', "inserted authored row");
    assert.equal(await evalView('document.getElementById("graph-selected").textContent'), section);
    assert.equal(await evalView('document.getElementById("writing-text").value'), "", "applied insertion clears the draft");
    assert.equal(await evalView('document.getElementById("writing-add").hidden'), true, "new line composer closes after insertion");
    assert.equal(await evalView('[...document.querySelectorAll(".writing-line textarea")].every(field => field.hidden)'), true, "transcript begins in compact reading state");
    await capture("writing-transcript.png");
    await click(".writing-line-summary");
    await set('.writing-line textarea', "Revised visual line.");
    await click('.writing-line:nth-child(2) .writing-line-summary');
    assert.equal(await evalView('document.querySelector(".writing-line textarea").hidden'), true, "opening another line closes the previous editor");
    assert.equal(await evalView('document.querySelector(".writing-line-heading small").textContent'), "Draft", "collapsed edited line is marked as a draft");
    await click('.writing-line .writing-line-summary');
    assert.equal(await evalView('document.querySelector(".writing-line textarea").value'), "Revised visual line.", "reopening a line keeps its draft");
    await click(".writing-line .writing-save");
    await wait('!document.getElementById("graph-proposal").hidden', "visual text proposal");
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("Cast.Guide: Revised visual line."), "applied visual text edit");
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => document.getText().includes("Cast.Guide: A new spoken line."), "undo visual line edit");
    await vscode.commands.executeCommand("undo");
    await waitFor(() => document.getText() === beforeWriting, "undo visual insertion");
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    await click("#writing-duplicate-section");
    await set("#graph-label", "start_copy");
    await click("#graph-propose");
    await wait('!document.getElementById("graph-proposal").hidden', "duplicate section proposal");
    assert.match(await evalView('document.getElementById("graph-after").textContent'), /\[start_copy\]/);
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("[start_copy]"), "duplicate section applied");
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    await click('.writing-line button[aria-label^="Duplicate authored line"]');
    await wait('!document.getElementById("graph-proposal").hidden', "duplicate line proposal");
    await click("#graph-apply");
    await waitFor(() => document.getText().split("[unused]")[0].match(/Cast\.Guide: Hello\./g)?.length === 2, "duplicate line applied");
    await openTools();
    await click('[data-graph-tab="write"]');
    await click('.writing-line button[aria-label="Remove outgoing choices and end after this line"]');
    await wait('!document.getElementById("graph-proposal").hidden', "ending edit proposal");
    await click("#graph-apply");
    await waitFor(() => document.getText().split("[unused]")[0].includes("Hello. (end)"), "ending edit applied");
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    for (let index = 0; index < 3; index++) {
      await vscode.commands.executeCommand("undo");
    }
    await waitFor(() => document.getText() === beforeWriting, "undo section duplication, line duplication and ending");
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    const selectText = (selector, text) => evalView(`(() => {
      const field = document.querySelector(${JSON.stringify(selector)});
      const start = field.value.indexOf(${JSON.stringify(text)});
      field.focus();
      field.setSelectionRange(start, start + ${JSON.stringify(text)}.length);
      field.dispatchEvent(new Event("select", { bubbles: true }));
    })()`);
    const format = name => click('[data-writing-format="' + name + '"]');
    await click("#writing-new-line");
    await set("#writing-text", "A 🦆 %{name} new line.");
    await click("#writing-add-choice");
    assert.equal(await evalView('document.getElementById("writing-add").hidden'), true, "choice composer closes the line composer");
    assert.equal(await evalView('document.getElementById("writing-new-line").textContent'), "Line draft", "closed composer exposes saved draft");
    await click("#writing-new-line");
    assert.equal(await evalView('document.getElementById("writing-text").value'), "A 🦆 %{name} new line.", "line composer retains text");
    assert.equal(await evalView('document.getElementById("writing-choice-add").hidden'), true, "only one new-item composer is open");
    await selectText("#writing-text", "name");
    await wait('!document.getElementById("writing-format-toolbar").hidden', "rich formatting toolbar");
    await format("emphasis");
    await wait('document.getElementById("writing-format-status").textContent.includes("placeholders")', "partial placeholder is rejected");
    assert.equal(await evalView('document.getElementById("writing-text").value'), "A 🦆 %{name} new line.");
    await selectText("#writing-text", "new");
    await format("emphasis");
    await wait('document.getElementById("writing-text").value === "A 🦆 %{name} [em]new[/em] line."', "format a new line draft using UTF-16");
    await wait('document.querySelector("#writing-preview-text strong")?.textContent === "new"', "live formatted draft preview");
    await selectText("#writing-text", "line");
    await click("#writing-effects-toggle");
    await format("wave");
    await wait('document.querySelector("#writing-preview-text .draft-wave")?.textContent === "line"', "live motion style preview");
    assert.equal(await evalView('document.getElementById("writing-preview-replay").hidden'), false);
    await click("#writing-preview-replay");
    await click("#writing-effects-toggle");
    await set("#writing-effect-kind", "pause");
    await click("#writing-effect-apply");
    await wait('document.getElementById("writing-text").value.includes("[pause=0.25]")', "pause inserted in draft");
    await wait('document.querySelector("#writing-preview-text .rich-annotation")?.textContent === "Pause 0.25s"', "live timing annotation");
    await evalView('document.getElementById("writing-draft-preview").scrollIntoView({ block: "center" })');
    await capture("writing-effects.png");
    await set("#writing-text", "A 🦆 %{name} [em]new[/em] line.");
    assert.equal(document.getText(), beforeWriting);
    await click("#writing-insert");
    await wait('!document.getElementById("graph-proposal").hidden', "formatted insertion source proposal");
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("A 🦆 %{name} [em]new[/em] line."), "formatted draft insertion applied");
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => document.getText() === beforeWriting, "undo formatted insertion");
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    await click(".writing-line-summary");
    await selectText(".writing-line textarea", "Hello");
    await format("emphasis");
    await wait('document.querySelector(".writing-line textarea").value === "[em]Hello[/em]."', "emphasis added to existing line draft");
    await format("thought");
    await wait('document.querySelector(".writing-line textarea").value === "[style=thought][em]Hello[/em][/style]."', "selection retained for nested formatting");
    await format("emphasis");
    await wait('document.querySelector(".writing-line textarea").value === "[style=thought]Hello[/style]."', "independent emphasis toggle");
    assert.equal(document.getText(), beforeWriting);
    await click(".writing-line .writing-save");
    await wait('!document.getElementById("graph-proposal").hidden', "formatted line edit source proposal");
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("Cast.Guide: [style=thought]Hello[/style]."), "formatted existing line applied");
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => document.getText() === beforeWriting, "undo formatted existing line");
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    await click("#writing-add-choice");
    await set("#writing-choice-text", "Visit pier");
    await selectText("#writing-choice-text", "Visit");
    await click("#writing-effects-toggle");
    assert.equal(await evalView('document.querySelector("#writing-effect-kind option[value=pause]").disabled'), true);
    await format("shake");
    await wait('document.querySelector("#writing-preview-text .draft-shake")?.textContent === "Visit"', "new choice motion preview");
    await set("#writing-choice-text", "Visit pier");
    await set("#writing-choice-target", "");
    await set("#writing-choice-label", "pier");
    await set("#writing-choice-opening", "At the pier.");
    await click("#writing-choice-insert");
    await wait('!document.getElementById("graph-proposal").hidden', "connected section and choice proposal");
    const connectedProposal = await evalView('document.getElementById("graph-after").textContent');
    assert.match(connectedProposal, /\[target:pier\]/);
    assert.match(connectedProposal, /\[pier\]/);
    assert.equal(document.getText(), beforeWriting);
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("-> Visit pier [target:pier]") &&
      document.getText().includes("[pier]"), "choice and section created atomically");
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    const choiceIds = () => evalView('[...document.querySelectorAll(".writing-choice")].map(row => row.dataset.choiceId)');
    const ids = await choiceIds();
    assert.equal(ids.length, 2);
    const addedChoice = ids[1];
    const choiceRow = '[data-choice-id="' + addedChoice + '"]';
    await click(choiceRow + " .writing-route");
    await set(choiceRow + " textarea", "Visit the pier");
    await set(choiceRow + ' select[aria-label^="Destination for choice"]', "unused");
    await selectText(choiceRow + " textarea", "Visit");
    await format("emphasis");
    await wait(`document.querySelector(${JSON.stringify(choiceRow + " textarea")}).value === "[em]Visit[/em] the pier"`, "rich choice draft format");
    await click(choiceRow + ' [aria-label^="Review choice"]');
    await wait('!document.getElementById("graph-proposal").hidden', "inline choice edit proposal");
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("-> [em]Visit[/em] the pier [target:unused]"), "choice text and destination updated");
    await openTools();
    await wait('[...document.querySelectorAll(".node-route strong")].some(node => node.textContent === "Visit")', "formatted choice appears on the map after source edit");
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    await click(choiceRow + ' [aria-label^="Duplicate choice"]');
    await wait('!document.getElementById("graph-proposal").hidden', "choice duplication proposal");
    await click("#graph-apply");
    await waitFor(() => document.getText().split("-> [em]Visit[/em] the pier [target:unused]").length === 3, "choice duplicated");
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    const copies = await choiceIds();
    assert.equal(copies.length, 3);
    assert.equal(copies[2], addedChoice);
    const duplicateChoice = copies[1];
    assert.notEqual(duplicateChoice, addedChoice);
    await click(choiceRow + ' [aria-label="Move choice up"]');
    await wait('!document.getElementById("graph-proposal").hidden', "choice reorder proposal");
    await click("#graph-apply");
    await waitFor(() => document.getText().indexOf("// @id " + addedChoice + "\n") <
      document.getText().indexOf("// @id " + duplicateChoice + "\n"), "choice order changed");
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    await click('[data-choice-id="' + duplicateChoice + '"] [aria-label^="Remove choice"]');
    await wait('!document.getElementById("graph-proposal").hidden', "choice removal proposal");
    await click("#graph-apply");
    await waitFor(() => !document.getText().includes("// @id " + duplicateChoice + "\n"), "choice removed");
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    for (let index = 0; index < 5; index++) await vscode.commands.executeCommand("undo");
    await waitFor(() => document.getText() === beforeWriting, "undo all visual choice operations");
    await openTools();
    if (process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) {
      fs.mkdirSync(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, { recursive: true });
      await vscode.commands.executeCommand("notifications.clearAll");
      await vscode.commands.executeCommand("workbench.action.closeSidebar");
      await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
      await vscode.commands.executeCommand("workbench.action.focusSecondEditorGroup");
      if ((await vscode.commands.getCommands()).includes("workbench.action.maximizeEditorGroup")) {
        await vscode.commands.executeCommand("workbench.action.maximizeEditorGroup");
      }
      await click("#dialogue-zoom-fit");
      await evalView("document.getElementById('dialogue-graph-scroll').scrollIntoView({block:'start'})");
      const all = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const page = await BrowserSession.connect(all.find(target => target.type === "page").webSocketDebuggerUrl);
      try {
        const shot = await page.send("Page.captureScreenshot", { format: "png" });
        fs.writeFileSync(path.join(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, "dialogue-graph-authoring.png"), Buffer.from(shot.data, "base64"));
      } finally { page.dispose(); }
    }
    // Replay the complete Flow creation action against saved project defaults.
    const root = path.dirname(path.dirname(mainPath));
    fs.appendFileSync(path.join(root, "tua.toml"), '\n[dialogue]\ndirectory = "story"\ncharacters = "graph_cast"\nrich_text = true\n');
    const font = path.join(root, "src", "manrope.ttf");
    fs.copyFileSync(path.resolve(__dirname, "../../../../../examples/dialogue/showcase/src/assets/fonts/manrope.ttf"), font);
    await vscode.workspace.getConfiguration("files").update("simpleDialog.enable", true, vscode.ConfigurationTarget.Global);
    await openTools();
    const workbenchTargets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const workbench = await BrowserSession.connect(workbenchTargets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      await workbench.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      const quickInput = title => workbench.evaluate(`(() => {
        const widget = document.querySelector(".quick-input-widget");
        const input = widget?.querySelector("input");
        if (!widget?.getClientRects().length || !input || !widget.textContent.includes(${JSON.stringify(title)})) return null;
        return { value: input.value };
      })()`);
      const enter = async () => {
        await workbench.send("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
        await workbench.send("Input.dispatchKeyEvent", { type: "keyUp", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
      };
      await wait('!!document.getElementById("dialogue-fonts")', "font selector available");
      await click("#dialogue-fonts");
      await waitFor(() => quickInput("Dialogue fonts"), "font scope selector");
      await enter();
      await waitFor(() => quickInput("Choose dialogue font"), "font asset selector");
      await workbench.send("Input.insertText", { text: "manrope.ttf" });
      await enter();
      await waitFor(() => /font = "manrope.ttf"/.test(fs.readFileSync(path.join(root, "tua.toml"), "utf8")), "font assignment saved");
      await wait('!!document.querySelector(".node-excerpt .dialogue-font-1")', "font assignment visible on Flow").catch(async error => {
        const state = await evalView(`({ title: document.getElementById("dialogue-fonts")?.title, excerpt: document.querySelector(".node-excerpt")?.outerHTML, fonts: [...document.fonts].map(font => font.family), body: document.body.innerText.slice(0, 500) })`);
        throw new Error(error.message + ": " + JSON.stringify(state));
      });
      await wait('document.fonts.load("12px dialogue-font-1").then(fonts => fonts.length > 0 && fonts.every(font => font.status === "loaded"))', "project font loads in webview");
      await click("#new-dialogue");
      await waitFor(() => quickInput("Document identity"), "new dialogue identity dialog");
      await workbench.send("Input.insertText", { text: "flow.created" });
      await waitFor(async () => (await quickInput("Document identity"))?.value === "flow.created", "dialogue identity entered");
      await enter();
      await waitFor(async () => (await quickInput("Create dialogue source"))?.value.endsWith("story/flow-created.tdialogue"), "configured starter destination");
      await enter();
      const createdPath = path.join(root, "src", "story", "flow-created.tdialogue");
      await waitFor(() => fs.existsSync(createdPath), "new dialogue written to configured folder");
      const created = fs.readFileSync(createdPath, "utf8");
      assert.match(created, /@document flow\.created/);
      assert.match(created, /@text rich/);
      assert.match(created, /@characters Cast "graph_cast"/);
      await wait('document.querySelector(".workspace-title h1")?.textContent === "flow-created.tdialogue" && document.querySelector(".dialogue-node")?.title === "start"', "new dialogue map opened");
    } finally { workbench.dispose(); }
  } finally {
    webview.browser.dispose();
  }
  console.log("REAL_SERVER_DIALOGUE_GRAPH_EDIT drag persistence, group, graph source proposals, undo/redo and character color editing passed");
}

module.exports = { verifyDialogueGraphEdit };
