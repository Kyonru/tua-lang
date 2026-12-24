"use strict";

const assert = require("assert/strict");
const fs = require("fs");
const path = require("path");
const vscode = require("vscode");
const { BrowserSession, waitFor } = require("./cdp");
const { spritePreviewHtml, spritePreviewErrorHtml } = require("../../src/love/sprite-preview/template");
const { stateMachinePreviewHtml: renderStateMachinePreviewHtml } = require("../../src/state-machines/template");
const { loadPortraits } = require("../../src/dialogue/media");
const { dialoguePreviewHtml: renderDialoguePreviewHtml } = require("../../src/dialogue/preview");
const { previewGraphAssets, previewGraphRoot } = require("../../src/shared/preview-graph/assets");
const { behaviorTreePreviewHtml } = require("../../src/behavior-trees/preview");
const { audioExplorerHtml, audioExplorerErrorHtml } = require("../../src/audio");
const { ecsExplorerHtml } = require("../../src/ecs/template");
const { moduleGraphHtml: renderModuleGraphHtml } = require("../../src/modules/template");
const { objectPoolExplorerHtml } = require("../../src/object-pools/template");
const { signalGraphHtml: renderSignalGraphHtml } = require("../../src/signals/signal-graph");
const { signalGraphViewModel } = require("../../src/signals/signal-graph");
const { ecsExplorerViewModel } = require("../../src/ecs/view-model");
const { objectPoolExplorerViewModel } = require("../../src/object-pools/view-model");
const { serverHealthHtml } = require("../../src/health/template");
const { serverHealthViewModel } = require("../../src/health/view-model");
const { proceduralPreviewHtml } = require("../../src/procedural/preview");
const { fontPreviewHtml } = require("../../src/love/assets/font-preview");
const { localizationHtml } = require("../../src/localization/template");
const { buildProfileModel } = require("../../src/profiler/model");
const { renderProfileHtml } = require("../../src/profiler/view");

async function run() {
  const extensionUri = vscode.Uri.file(path.resolve(__dirname, "../.."));
  const propertiesDir = vscode.Uri.joinPath(extensionUri, "assets", "layout-properties");
  const panel = vscode.window.createWebviewPanel("tuaPreviewTest", "Tua Preview Test", vscode.ViewColumn.One, {
    enableScripts: true,
    localResourceRoots: [propertiesDir, vscode.Uri.file(path.join(__dirname, "../../../../examples/love/love-full/game/assets")), previewGraphRoot(extensionUri)],
  });
  const dialoguePreviewHtml = (webview, uri, preview, message, mock) =>
    renderDialoguePreviewHtml(webview, uri, preview, message, mock, previewGraphAssets(webview, extensionUri));
  const stateMachinePreviewHtml = (webview, model) =>
    renderStateMachinePreviewHtml(webview, model, previewGraphAssets(webview, extensionUri));
  const moduleGraphHtml = (webview, model) =>
    renderModuleGraphHtml(webview, model, previewGraphAssets(webview, extensionUri));
  const signalGraphHtml = (webview, model) =>
    renderSignalGraphHtml(webview, model, previewGraphAssets(webview, extensionUri));
  const messages = [];
  panel.webview.onDidReceiveMessage((message) => messages.push(message));
  const png = fs.readFileSync(path.join(__dirname, "../fixtures/player.png"));
  const animation = (name, from, to, loop) => ({ name, from, to, row: 0, fps: 12, frames: [], durationValues: [], metadata: [], loop });
  const model = {
    source: "player.tua",
    sprites: [{ name: "Player", imagePath: "player.png", imageUri: `data:image/png;base64,${png.toString("base64")}`,
      frame: { width: 16, height: 16, border: 0, left: 0, top: 0 }, diagnostics: [],
      animations: [animation("idle", 0, 3, true), animation("attack", 4, 7, false)],
    }],
  };
  panel.webview.html = spritePreviewHtml(panel.webview, model);
  const target = await waitFor(async () => {
    const targets = await (await fetch(`http://127.0.0.1:${process.env.TUA_PREVIEW_CDP_PORT}/json/list`)).json();
    return targets.find((item) => item.type === "iframe" && item.url.startsWith("vscode-webview:"));
  }, "preview debugging target");
  const browser = await BrowserSession.connect(target.webSocketDebuggerUrl);
  const targets = await (await fetch(`http://127.0.0.1:${process.env.TUA_PREVIEW_CDP_PORT}/json/list`)).json();
  const workbench = await BrowserSession.connect(targets.find(item => item.type === "page").webSocketDebuggerUrl);
  await workbench.send("Page.bringToFront");
  const screenshot = async (name) => {
    if (!process.env.TUA_PREVIEW_SCREENSHOTS) return;
    fs.mkdirSync(process.env.TUA_PREVIEW_SCREENSHOTS, { recursive: true });
    const image = await workbench.send("Page.captureScreenshot");
    fs.writeFileSync(path.join(process.env.TUA_PREVIEW_SCREENSHOTS, name + ".png"), Buffer.from(image.data, "base64"));
  };
  let context;
  let reloadSerial = 0;
  let currentTitle = "Tua Sprite Preview";
  let currentReady = "true";
  const evaluate = async (expression) => {
    try {
      return await browser.evaluate(expression, context);
    } catch (error) {
      // Chromium rejected the request before execution because VS Code
      // replaced its context. Reacquire the same loaded document once.
      if (error.message !== "Cannot find context with specified id") throw error;
      context = await browser.documentContext(currentTitle, currentReady);
      return browser.evaluate(expression, context);
    }
  };
  const load = async (html, title) => {
    // Match a user-initiated reload: let the host receive queued setState calls
    // before replacing the document from outside the webview.
    const serial = ++reloadSerial;
    await evaluate(`vscode.postMessage({ command: "test:flush", serial: ${serial} })`);
    await waitFor(() => messages.some(message => message.command === "test:flush" && message.serial === serial), "persisted preview state");
    const marked = html.replace(/<body(?=[\s>])/i, `<body data-tua-test-load="${serial}"`);
    assert.notEqual(marked, html, "preview HTML has a body to identify the loaded document");
    currentTitle = title;
    currentReady = `document.body?.dataset.tuaTestLoad === ${JSON.stringify(String(serial))} && typeof vscode !== 'undefined'`;
    panel.webview.html = marked;
    context = await browser.documentContext(currentTitle, currentReady);
  };
  try {
    context = await browser.documentContext(currentTitle, currentReady);
    await waitFor(() => evaluate("document.querySelectorAll('.frame-chip').length === 4 && !document.querySelector('.play').disabled"), "decoded sprite image");
    // A controlled browser clock avoids desktop occlusion throttling rAF on CI.
    await evaluate(`(() => {
      if (document.querySelector('.play').textContent === 'Pause') document.querySelector('.play').click();
      globalThis.previewHidden = false;
      Object.defineProperty(document, 'hidden', { get: () => previewHidden });
      globalThis.animationFramesForTest = new Map();
      globalThis.previewFrameId = 0;
      globalThis.previewTime = performance.now();
      globalThis.requestAnimationFrame = callback => { const id = ++previewFrameId; animationFramesForTest.set(id, callback); return id; };
      globalThis.cancelAnimationFrame = id => animationFramesForTest.delete(id);
      globalThis.advancePreview = count => {
        for (let i = 0; i < count; i++) {
          previewTime += 17;
          const callbacks = [...animationFramesForTest.values()];
          animationFramesForTest.clear();
          callbacks.forEach(callback => callback(previewTime));
        }
      };
      document.querySelector('.play').click();
      globalThis.chip = document.querySelector('.frame-chip');
      chip.focus();
      advancePreview(30);
    })()`);
    assert.equal(await evaluate("chip.isConnected && document.activeElement === chip"), true, "playback preserves frame-button identity and keyboard focus");
    assert.equal(await evaluate("document.querySelector('.sheet-canvas').width <= 320"), true);
    assert.equal(await evaluate("previewHidden = true; document.dispatchEvent(new Event('visibilitychange')); animationFramesForTest.size"), 0, "hidden previews stop requesting frames");
    await evaluate("previewHidden = false; document.dispatchEvent(new Event('visibilitychange')); document.querySelectorAll('.animation-tabs button')[1].click(); advancePreview(40)");
    assert.equal(await evaluate("document.querySelector('.play').textContent"), "Play", "non-looping animations stop at their end");
    assert.equal(await evaluate("animationFramesForTest.size"), 0, "paused previews stop requesting frames");
    assert.equal(await evaluate("Object.values(vscode.getState().sprites)[0].playing"), false, "completed playback is persisted immediately");
    assert.equal(await evaluate("document.querySelector('.play').click(); document.querySelector('.frame-value').textContent.includes('(1/4)')"), true, "Play restarts a completed animation");
    await evaluate("document.querySelectorAll('.frame-chip')[1].click(); const speed = document.querySelector('.speed'); speed.value = '1.5'; speed.dispatchEvent(new Event('input')); const zoom = document.querySelector('.zoom'); zoom.value = '2'; zoom.dispatchEvent(new Event('input'));");
    await load(spritePreviewHtml(panel.webview, model), "Tua Sprite Preview");
    await waitFor(() => evaluate("document.querySelector('.frame-value')?.textContent.includes('(2/4)')"), "restored paused frame");
    assert.deepEqual(await evaluate("[document.querySelector('.animation-tabs .active').textContent, document.querySelector('.speed').value, document.querySelector('.zoom').value, document.querySelector('.play').textContent]"), ["attack", "1.5", "2", "Play"]);

    assert.equal(await evaluate("document.getElementById('reload-preview').click(); document.getElementById('reload-preview').disabled"), true);
    assert.equal(await evaluate("window.dispatchEvent(new MessageEvent('message', { data:{command:'reloadComplete'} })); document.getElementById('reload-preview').disabled"), false, "reload remains available if the server cannot refresh");
    await screenshot("animation");
    await workbench.send("Emulation.setDeviceMetricsOverride", { width: 640, height: 900, deviceScaleFactor: 1, mobile: false });
    await waitFor(() => workbench.evaluate("window.innerWidth <= 640"), "narrow animation viewport");
    assert.equal(await evaluate("document.querySelector('.stage').getBoundingClientRect().bottom <= document.querySelector('.inspector').getBoundingClientRect().top + 1"), true, "narrow preview must not cover playback controls");
    assert.equal(await evaluate("document.documentElement.scrollWidth <= window.innerWidth + 1"), true, "narrow animation layout must not overflow the page");
    assert.equal(await evaluate("document.querySelector('.timeline').getBoundingClientRect().top < 900"), true, "frame timing must be visible in a narrow preview without scrolling");
    await screenshot("animation-narrow");
    await workbench.send("Emulation.clearDeviceMetricsOverride");
    const timed = { ...model, source: "timed.tua", sprites: [{ ...model.sprites[0],
      animations: [{ ...model.sprites[0].animations[0], durationValues: [0.05, 0.2, 0.1, 0.15] }],
    }] };
    await load(spritePreviewHtml(panel.webview, timed), "Tua Sprite Preview");
    await waitFor(() => evaluate("document.querySelectorAll('.frame-chip').length === 4"), "timed sprite frames");
    assert.deepEqual(await evaluate("[...document.querySelectorAll('.frame-chip small')].map(item => item.textContent)"), ["50 ms", "200 ms", "100 ms", "150 ms"], "frame timeline shows configured durations");
    assert.equal(await evaluate("document.querySelector('.frame-chip').getAttribute('aria-label').includes('50 milliseconds')"), true, "frame duration is available to screen readers");
    await load(spritePreviewHtml(panel.webview, { ...model, source: "other.tua" }), "Tua Sprite Preview");
    await waitFor(() => evaluate("document.querySelector('.animation-tabs .active')?.textContent === 'idle'"), "independent source selection");
    const bordered = { ...model, source: "bordered.tua", sprites: [{ ...model.sprites[0],
      frame: { width: 16, height: 16, border: 1, left: 0, top: 0 },
      animations: [animation("spaced", 0, 2, true)],
    }] };
    await load(spritePreviewHtml(panel.webview, bordered), "Tua Sprite Preview");
    await waitFor(() => evaluate("document.querySelectorAll('.frame-chip').length === 3"), "bordered sprite frames");
    await evaluate("document.querySelectorAll('.frame-chip')[1].click()");
    assert.equal(await evaluate("document.querySelector('.rect-value').textContent"), "17,0 16x16",
      "sprite preview treats border as spacing between cells");
    const oversized = { ...model, source: "oversized.tua", sprites: [{ ...model.sprites[0],
      animations: [animation("oversized", 0, 13, true)],
    }] };
    await load(spritePreviewHtml(panel.webview, oversized), "Tua Sprite Preview");
    await waitFor(() => evaluate("document.querySelector('.frame-chip.invalid') !== null"), "out-of-bounds frame preflight");
    assert.equal(await evaluate("document.querySelector('.frame-count').textContent.includes('outside image')"), true);
    assert.equal(await evaluate("document.querySelector('.frame-chip.invalid').getAttribute('aria-label').includes('outside image')"), true);
    await evaluate("document.querySelector('.frame-chip.invalid').click()");
    assert.equal(await evaluate("document.querySelector('.stage-status').textContent.includes('outside the')"), true);
    const broken = { ...model, sprites: [{ ...model.sprites[0], imageUri: "data:image/png;base64,bm90LWFuLWltYWdl" }] };
    await load(spritePreviewHtml(panel.webview, broken), "Tua Sprite Preview");
    await waitFor(() => evaluate("document.querySelector('.stage-status')?.textContent.includes('Could not decode')"), "corrupt image feedback");
    assert.equal(await evaluate("document.querySelector('.play').disabled"), true);
    const reloadCount = messages.filter(message => message.command === "reload").length;
    await load(spritePreviewErrorHtml(panel.webview, "player.tua", "Inspection failed"), "Tua Sprite Preview");
    await evaluate("document.getElementById('retry').click()");
    await waitFor(() => messages.filter(message => message.command === "reload").length > reloadCount, "preview retry action");

    const range = { start: { line: 0, character: 0 }, end: { line: 0, character: 1 } };
    const machine = (name) => ({ name, initial: "idle", range, selectionRange: range,
      states: ["idle", "running", "paused"].map((name) => ({ name, range })),
      transitions: [
        { id: `${name}:start:0`, event: "start", from: ["idle"], to: "running", range, selectionRange: range },
        { id: `${name}:pause:1`, event: "pause", from: ["running"], to: "paused", range, selectionRange: range },
      ],
    });
    const graph = { source: "file:///actor.tua", sourceLabel: "actor.tua", machines: [machine("menu"), machine("player")] };
    await load(stateMachinePreviewHtml(panel.webview, graph), "Tua State Machine Preview");
    await evaluate("drawConnections()");
    assert.equal(await evaluate("document.querySelectorAll('.transition-item').length"), 2, "machine overview lists every event route independently of graph-line overlap");
    await screenshot("state-machine-routes");
    await evaluate("document.querySelector('.transition-item').click()");
    assert.equal(await evaluate("document.querySelector('.edge-label.selected')?.textContent"), "start", "route list selects and highlights the matching diagram edge");
    assert.equal(await evaluate("document.querySelectorAll('.state-node.route-endpoint').length"), 2, "selected route highlights both endpoint states");
    await evaluate("(() => { const picker = document.getElementById('machine-picker'); picker.value = '1'; picker.dispatchEvent(new Event('change')); })()");
    await panel.webview.postMessage({ command: "tua/liveStateMachine", runtime: {
      status: "connected", sessionTitle: "Player 1", state: "running", receivedAt: Date.now(),
    } });
    await waitFor(() => evaluate("document.querySelector('[data-state=running]').classList.contains('live-current')"), "selected live state overlay");
    assert.equal(await evaluate("document.querySelector('[data-state=running]').getAttribute('aria-current')"), "true");
    assert.equal(await evaluate("document.getElementById('runtime-status').textContent.includes('Live sample')"), true);
    await panel.webview.postMessage({ command: "tua/liveStateMachine", runtime: {
      status: "ended", sessionTitle: "Player 1", state: "deleted", receivedAt: Date.now(),
    } });
    await waitFor(() => evaluate("document.getElementById('runtime-status').textContent.includes('not in diagram')"), "unmatched runtime state notice");
    assert.equal(await evaluate("document.querySelectorAll('.state-node.live-current').length"), 0);
    // Run the normal layout callback explicitly when macOS occlusion suspends rAF.
    await evaluate("drawConnections()");
    await waitFor(() => evaluate("document.querySelectorAll('.edge-label').length === 2"), "state graph routes");
    assert.equal(await evaluate("document.querySelectorAll('.connection-hit').length"), 2, "each arrow has a pointer target");
    await evaluate("document.querySelector('.connection-hit').dispatchEvent(new MouseEvent('mouseover', {bubbles:true}))");
    assert.equal(await evaluate("document.querySelector('path.connection').classList.contains('hovered')"), true, "arrow hover highlights its route");
    await evaluate("document.querySelector('.connection-hit').dispatchEvent(new MouseEvent('click', {bubbles:true}))");
    assert.equal(await evaluate("document.querySelector('.edge-label.selected')?.textContent"), "start", "arrow click selects its transition");
    assert.equal(await evaluate("globalThis.node = document.querySelector('[data-state=running]'); node.focus(); node.click(); node.isConnected && document.activeElement === node"), true, "graph selection preserves focus");
    await evaluate("node.dispatchEvent(new MouseEvent('dblclick', { bubbles:true }))");
    await waitFor(() => messages.some((message) => message.command === "openLocation"), "double-click source navigation");
    assert.equal(await evaluate("globalThis.edge = document.querySelector('.edge-label'); edge.focus(); edge.click(); edge.isConnected && document.activeElement === edge"), true, "transition selection preserves focus");
    const reordered = { ...graph, machines: [machine("player"), machine("menu")] };
    reordered.machines[0].transitions[0].id = "player:start:5";
    await load(stateMachinePreviewHtml(panel.webview, reordered), "Tua State Machine Preview");
    await evaluate("drawConnections()");
    await waitFor(() => evaluate("document.querySelector('.edge-label.selected')?.textContent === 'start'"), "restored transition selection");
    assert.equal(await evaluate("document.querySelector('#machine-picker').selectedOptions[0].textContent"), "player");
    const pathBeforeZoom = await evaluate("document.querySelector('path.connection')?.getAttribute('d')");
    await evaluate("document.getElementById('zoom-in').click(); drawConnections()");
    await waitFor(() => evaluate("document.getElementById('zoom-level').textContent === '120%'"), "state graph zoom in");
    assert.equal(await evaluate("document.querySelector('path.connection')?.getAttribute('d')"), pathBeforeZoom, "zoom keeps graph routes aligned with states");
    await evaluate("document.querySelector('#graph .react-flow__pane').dispatchEvent(new WheelEvent('wheel', {deltaY:-40, ctrlKey:true, bubbles:true, cancelable:true, clientX:200, clientY:200}))");
    await waitFor(() => evaluate("viewport.scale() > 1.2"), "Control-wheel gesture zooms the graph");
    await evaluate("document.getElementById('zoom-fit').click()");
    await waitFor(() => evaluate("viewport.scale() <= 1"), "Fit keeps the whole graph visible");
    await screenshot("state-machine");
    await workbench.send("Emulation.setDeviceMetricsOverride", { width: 640, height: 900, deviceScaleFactor: 1, mobile: false });
    await waitFor(() => workbench.evaluate("window.innerWidth <= 640"), "narrow graph viewport");
    assert.equal(await evaluate("document.documentElement.scrollWidth <= window.innerWidth + 1"), true, "narrow graph layout must not overflow the page");
    await screenshot("state-machine-narrow");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    await workbench.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 960, deviceScaleFactor: 1, mobile: false });
    await waitFor(() => workbench.evaluate("window.innerWidth >= 1440"), "expanded graph viewport");
    const crowdedStates = ["idle", "running", "paused", "complete"];
    const crowdedTransitions = [
      ["start", "idle", "running"], ["resume", "idle", "running"],
      ["pause", "running", "paused"], ["finish", "running", "complete"],
      ["continue", "paused", "running"], ["reset", "complete", "idle"],
      ["tick", "running", "running"], ["refresh", "running", "running"],
      ["skip", "paused", "complete"], ["retry", "complete", "running"],
    ].map(([event, from, to], index) => ({
      id: "crowded:" + index, event, from: [from], to, range, selectionRange: range,
    }));
    await load(stateMachinePreviewHtml(panel.webview, {
      source: "file:///crowded.tua", sourceLabel: "crowded.tua",
      machines: [{ name: "crowded", initial: "idle", range, selectionRange: range,
        states: crowdedStates.map(name => ({ name, range })), transitions: crowdedTransitions }],
    }), "Tua State Machine Preview");
    await waitFor(() => evaluate("document.querySelectorAll('.edge-label').length === 10"), "crowded state graph routes");
    await waitFor(() => evaluate("document.getElementById('graph').clientWidth > 0 && document.getElementById('graph').clientHeight > 0"), "crowded graph viewport");
    assert.equal(await evaluate("new Set([...document.querySelectorAll('path.connection')].map(path => getComputedStyle(path).stroke)).size >= 4"), true, "outgoing routes have source-state colors");
    assert.equal(await evaluate("(() => { const labels = [...document.querySelectorAll('.edge-label')].map(node => node.getBoundingClientRect()); return labels.every((a,i) => labels.slice(i+1).every(b => a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top)); })()"), true, "crowded event labels do not overlap");
    await evaluate("document.getElementById('zoom-fit').click()");
    await waitFor(() => evaluate("viewport.scale() < 1"), "fit crowded graph");
    await screenshot("state-machine-crowded");
    await evaluate("document.querySelector('[data-state=running]').click()");
    await waitFor(() => evaluate("document.querySelectorAll('path.connection.related').length === 8 && document.querySelectorAll('path.connection.dimmed').length === 2"), "state selection emphasizes only its incoming and outgoing transitions");
    await screenshot("state-machine-crowded-selected");
    await workbench.send("Emulation.setDeviceMetricsOverride", { width: 640, height: 900, deviceScaleFactor: 1, mobile: false });
    const behaviorNode = (kind, line, children = []) => ({ kind, range: { start: { line, character: 0 }, end: { line, character: 8 } }, children });
    const behavior = [{ name: "patrol", root: behaviorNode("selector", 1, [
      behaviorNode("sequence", 2, [behaviorNode("condition", 3), behaviorNode("action", 4)]),
      behaviorNode("wait", 5),
      behaviorNode("dynamic", 6),
    ]) }];
    await load(behaviorTreePreviewHtml(panel.webview, "file:///actor.tua", behavior), "Behavior Tree Preview");
    await waitFor(() => evaluate("document.querySelectorAll('.node').length === 6"), "behavior tree nodes");
    assert.equal(await evaluate("document.querySelector('.tree > li > .node-frame .node').getBoundingClientRect().bottom < document.querySelector('.tree ul .node').getBoundingClientRect().top"), true, "children sit below their parent");
    assert.equal(await evaluate("document.documentElement.scrollWidth <= window.innerWidth + 1"), true, "wide tree stays inside the scroll region");
    assert.equal(await evaluate("(() => { const region = document.querySelector('.tree-scroll').getBoundingClientRect(); const root = document.querySelector('.tree > li > .node-frame .node').getBoundingClientRect(); return root.left >= region.left && root.right <= region.right; })()"), true, "root is visible when the tree is wider than the editor");
    assert.deepEqual(await evaluate("[...document.querySelectorAll('.tree > li > ul > li > .edge-order')].map(node => node.textContent)"), ["1", "2", "3"], "child order is visible on the branches");
    await evaluate("document.querySelector('.tree-zoom [data-zoom=in]').click()");
    assert.equal(await evaluate("document.querySelector('.tree-zoom output').textContent"), "120%", "behavior tree zooms");
    await evaluate("document.querySelector('.branch-toggle').click()");
    assert.equal(await evaluate("document.querySelector('.tree > li > ul').hidden && document.querySelector('.branch-toggle').getAttribute('aria-expanded') === 'false'"), true, "branch collapse hides descendants accessibly");
    await load(behaviorTreePreviewHtml(panel.webview, "file:///actor.tua", behavior), "Behavior Tree Preview");
    assert.equal(await evaluate("document.querySelector('.tree > li > ul').hidden"), true, "collapsed branch survives preview refresh");
    assert.equal(await evaluate("document.querySelector('.tree-zoom output').textContent"), "120%", "behavior tree zoom survives refresh");
    await evaluate("document.querySelector('.tree-zoom [data-zoom=fit]').click()");
    await evaluate("document.querySelector('.branch-toggle').click()");
    assert.equal(await evaluate("document.querySelector('.tree > li > ul').hidden"), false, "branch can expand again");
    const expandedBounds = await evaluate("(() => { const element = document.querySelector('.tree-scroll'); const region = element.getBoundingClientRect(); const root = document.querySelector('.tree > li > .node-frame').getBoundingClientRect(); return {left:root.left,right:root.right,regionLeft:region.left,regionRight:region.right,scrollLeft:element.scrollLeft,scrollWidth:element.scrollWidth}; })()");
    assert(expandedBounds.left >= expandedBounds.regionLeft && expandedBounds.right <= expandedBounds.regionRight, "expanded branch remains in view: " + JSON.stringify(expandedBounds));
    await evaluate("document.querySelector('.node--leaf').click()");
    await waitFor(() => messages.some((message) => message.command === "openLocation" && message.uri === "file:///actor.tua"), "behavior node source navigation");
    await screenshot("behavior-tree-narrow");
    await workbench.send("Emulation.clearDeviceMetricsOverride");
    await screenshot("behavior-tree");
    const dialogueRange = { start: { line: 2, character: 0 }, end: { line: 2, character: 8 } };
    const dialogue = { sections: [{ label: "arrival", range: dialogueRange, lines: [{ text: "Welcome, %{name}.", speaker: "Guide", range: dialogueRange, choices: [{ text: "Continue", visibleCondition: true }] }] }], routes: [{ section: 0, line: 0, choice: 0, kind: "choice", target: "arrival", range: dialogueRange }, { section: 0, line: 0, choice: null, kind: "fallback", target: "arrival", range: dialogueRange }] };
    const mapDialogue = {
      sections: ["arrival", "decision", "farewell", "aside"].map(label => ({ label, range: dialogueRange, lines: [] })),
      routes: [
        { section: 0, target: "decision", kind: "wait", range: dialogueRange },
        { section: 1, target: "farewell", kind: "branchTrue", range: dialogueRange },
        { section: 1, target: "arrival", kind: "branchFalse", range: dialogueRange },
        { section: 2, target: "farewell", kind: "choice", range: dialogueRange },
      ],
    };
    mapDialogue.sections[1].lines.push({ speaker: "Guide", text: "The road forks here.", range: dialogueRange });
    const focusDialogue = () => evaluate(`(() => {
      if (document.getElementById("dialogue-panel").hidden) document.getElementById("flow-reader").click();
      if (!document.getElementById("flow-pane").hidden) document.getElementById("expand-dialogue").click();
      document.querySelector('[data-graph-tab="read"]').click();
    })()`);
    const graphOnly = () => evaluate(`(() => {
      if (!document.getElementById("dialogue-panel").hidden) document.getElementById("flow-reader").click();
      document.querySelector(".dialogue-map").scrollIntoView();
    })()`);
    const writingDialogue = { sections: [{ label: "start", range: dialogueRange, lines: [{ id: "welcome", text: "Welcome.", end: true, range: dialogueRange }] }], routes: [], authoringSpeakers: [{ id: "Cast.Guide", name: "Mara" }] };
    await load(dialoguePreviewHtml(panel.webview, "file:///writing.tdialogue", writingDialogue), "Dialogue Preview");
    assert.equal(await evaluate("!document.getElementById('flow-pane').hidden && !document.getElementById('dialogue-panel').hidden"), true, "new dialogue opens with graph and dialogue together");
    await evaluate("document.querySelector('[data-edit-line=welcome]').click()");
    assert.equal(await evaluate("document.querySelector('[data-graph-tab=write]').getAttribute('aria-pressed')"), "true");
    assert.equal(await evaluate("document.getElementById('writing-format-toolbar').hidden"), true, "plain dialogue has no rich formatting toolbar");
    assert.equal(await evaluate("document.activeElement === document.querySelector('.writing-line textarea')"), true, "edit action focuses the same line");
    await evaluate("document.getElementById('expand-dialogue').click()");
    assert.equal(await evaluate("document.getElementById('flow-pane').hidden"), true, "dialogue can expand");
    await evaluate("document.getElementById('expand-dialogue').click()");
    assert.equal(await evaluate("!document.getElementById('flow-pane').hidden"), true, "restore split keeps authoring open");
    assert.ok(await evaluate("document.querySelector('.writing-line textarea').value.length > 0"));
    await evaluate(`(() => { const input = document.querySelector(".writing-line textarea"); input.value = "New visual draft"; input.dispatchEvent(new Event("input")); document.querySelector(".writing-line .writing-save").click(); })()`);
    await waitFor(() => messages.some(message => message.command === "dialogueGraphPropose" && message.edit.kind === "writeLine" && message.edit.text === "New visual draft"), "visual line edit request");
    await panel.webview.postMessage({ type: "dialogueGraphProposal", id: 123, before: "Old", after: "New visual draft" });
    await waitFor(() => evaluate("!document.getElementById('graph-proposal').hidden"), "visual writing edit review");
    await screenshot("dialogue-visual-writing");
    await evaluate("document.getElementById('graph-cancel').click(); document.querySelector('.writing-row-actions button:nth-child(2)').click(); document.getElementById('flow-reader').click()");
    const richWritingUri = "file:///rich-writing.tdialogue";
    await load(dialoguePreviewHtml(panel.webview, richWritingUri, { ...writingDialogue, richText: true }), "Dialogue Preview");
    await evaluate("document.querySelector('[data-edit-line=welcome]').click()");
    await evaluate(`(() => {
      const input = document.querySelector(".writing-line textarea");
      input.focus(); input.setSelectionRange(0, 7); input.dispatchEvent(new Event("select", { bubbles: true }));
      document.querySelector('[data-writing-format="emphasis"]').click();
    })()`);
    const formatRequest = await waitFor(() => messages.find(message => message.command === "dialogueFormatDraft" && !message.preview && message.uri === richWritingUri), "draft formatting request");
    await evaluate(`(() => {
      const input = document.querySelector(".writing-line textarea");
      input.value = "New draft"; input.dispatchEvent(new Event("input", { bubbles:true }));
      input.setSelectionRange(0,3); input.dispatchEvent(new Event("select", { bubbles:true }));
      document.querySelector('[data-writing-format="emphasis"]').click();
    })()`);
    const currentFormat = await waitFor(() => messages.find(message => message.command === "dialogueFormatDraft" && !message.preview && message.uri === richWritingUri && message.request !== formatRequest.request), "new formatting request");
    await panel.webview.postMessage({ type: "dialogueFormatDraft", uri: richWritingUri, request: formatRequest.request, start: 0, end: 7, text: "[em]Welcome[/em]" });
    await panel.webview.postMessage({ type: "dialogueFormatDraft", uri: richWritingUri, request: currentFormat.request, start: 0, end: 3, text: "[em]New[/em]" });
    await waitFor(() => evaluate("document.querySelector('.writing-line textarea').value === '[em]New[/em] draft'"), "stale format response ignored and latest draft formatted");
    assert.equal(await evaluate("document.querySelector('.writing-line textarea').selectionEnd - document.querySelector('.writing-line textarea').selectionStart"), 12, "formatted fragment stays selected");
    await load(dialoguePreviewHtml(panel.webview, "file:///map.tdialogue", mapDialogue), "Dialogue Preview");
    assert.equal(await evaluate("!document.getElementById('flow-pane').hidden && !document.getElementById('dialogue-panel').hidden"), true, "new dialogue opens with graph and reader");
    await focusDialogue();
    assert.equal(await evaluate("document.querySelector('[data-section=\"0\"]').hidden"), false);
    await evaluate("document.querySelector('main [data-follow=\"1\"]').click()");
    assert.equal(await evaluate("document.querySelector('[data-section=\"1\"]').hidden"), false);
    assert.equal(await evaluate("document.activeElement.textContent"), "decision");
    await evaluate("document.getElementById('reader-back').click()");
    assert.equal(await evaluate("document.querySelector('[data-section=\"0\"]').hidden"), false);
    await evaluate("document.querySelector('main [data-follow=\"1\"]').click(); document.querySelector('[data-section=\"1\"] [data-follow=\"0\"]').click()");
    assert.equal(await evaluate("document.querySelectorAll('#reader-history button').length"), 3, "cycles remain navigable");
    await evaluate("document.getElementById('reader-restart').click()");
    assert.equal(await evaluate("document.getElementById('reader-back').disabled"), true);

    await graphOnly();
    await waitFor(() => evaluate("document.querySelectorAll('.dialogue-node').length === 4 && document.querySelectorAll('#dialogue-graph .react-flow__edge-path').length === 4"), "React Flow dialogue nodes and routes");
    assert.deepEqual(await evaluate("[...document.querySelectorAll('.dialogue-route-destination')].map(el => el.textContent).sort()"), ["1", "2", "3", "4"], "each automatic route repeats its number at the destination");

    assert.equal(await evaluate("[...document.querySelectorAll('.dialogue-node .node-excerpt')].some(node => node.textContent.includes('Guide · The road forks here.'))"), true, "map cards preview authored speaker text");
    assert.equal(await evaluate("getComputedStyle(document.querySelector('.section-picker')).display !== 'none'"), true, "flow retains direct section navigation");
    await evaluate("document.getElementById('dialogue-zoom-reset').click()");
    await waitFor(() => evaluate("document.getElementById('dialogue-zoom-level').textContent === '100%'"), "reset initial fitted zoom");
    await evaluate("document.getElementById('dialogue-zoom-in').click()");
    await waitFor(() => evaluate("document.getElementById('dialogue-zoom-level').textContent === '120%'"), "map zoom in");
    await evaluate("document.getElementById('dialogue-graph-scroll').dispatchEvent(new KeyboardEvent('keydown', { key: '0', bubbles: true }))");
    await waitFor(() => evaluate("document.getElementById('dialogue-zoom-level').textContent === '100%'"), "keyboard zoom reset");
    await evaluate("document.querySelector('.dialogue-edge').focus(); document.activeElement.click()");
    assert.equal(await evaluate("document.activeElement.closest('li').id"), "dialogue-route-1");
    assert.equal(await evaluate("document.getElementById('dialogue-path-1').classList.contains('selected')"), true);
    await evaluate("document.activeElement.click()");
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === "file:///map.tdialogue"), "map route navigation");
    const initialRoute = await evaluate("document.getElementById('dialogue-path-1').getAttribute('d')");
    await waitFor(() => evaluate("document.querySelectorAll('.dialogue-route-grip').length === 2"), "selected connector has two bend handles");
    await evaluate("document.querySelector('.dialogue-route-grip[data-bend=source]').dispatchEvent(new KeyboardEvent('keydown', {key:'ArrowRight', bubbles:true}))");
    await waitFor(async () => (await evaluate("document.getElementById('dialogue-path-1').getAttribute('d')")) !== initialRoute, "keyboard moves connector bend");
    await waitFor(() => messages.some(message => message.command === "dialogueLayout" && message.layout.some(row => row.routing)), "manual connector layout persisted");
    await evaluate("document.querySelector('.map-header').scrollIntoView({block:'start'})");
    await screenshot("dialogue-connector-routing");
    await evaluate("document.getElementById('dialogue-reset-route').click()");
    await waitFor(async () => (await evaluate("document.getElementById('dialogue-path-1').getAttribute('d')")) === initialRoute, "reset connector restores automatic route");

    await evaluate("document.querySelector('.dialogue-map').scrollIntoView()");
    await evaluate("document.getElementById('dialogue-zoom-in').click()");
    await waitFor(() => evaluate("document.getElementById('dialogue-zoom-level').textContent === '120%'"), "zoom before refreshing map");
    await load(dialoguePreviewHtml(panel.webview, "file:///map.tdialogue", mapDialogue), "Dialogue Preview");
    await waitFor(() => evaluate("document.querySelectorAll('.dialogue-node').length === 4 && document.querySelectorAll('#dialogue-graph .react-flow__edge-path').length === 4"), "restored map");
    assert.equal(await evaluate("document.querySelector('.dialogue-map').open"), true, "map stays expanded after refresh");
    assert.equal(await evaluate("document.getElementById('dialogue-zoom-level').textContent"), "120%", "map zoom survives refresh");
    await evaluate("document.getElementById('dialogue-zoom-reset').click(); document.querySelector('.dialogue-map').scrollIntoView()");
    await evaluate("document.querySelector('.dialogue-node [data-select-section=\"1\"]').click()");
    assert.equal(await evaluate("document.querySelector('[data-section=\"1\"]').hidden"), false);
    await waitFor(() => evaluate("document.getElementById('dialogue-path-3')?.classList.contains('selected')"), "section routes highlighted");
    await screenshot("dialogue-conversation-map");
    await workbench.send("Emulation.setDeviceMetricsOverride", { width: 900, height: 740, deviceScaleFactor: 1, mobile: false });
    assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true, "map stays within narrow pane");
    await evaluate("document.getElementById('dialogue-zoom-fit').click(); document.querySelector('.dialogue-map').scrollIntoView()");
    await screenshot("dialogue-conversation-map-narrow");
    await workbench.send("Emulation.clearDeviceMetricsOverride");
    const organizedSections = ["arrival", "guide", "market", "dock", "collect", "listen", "wait", "departure"].map(label => ({
      label, range: dialogueRange, lines: [{ id: label, text: label === "arrival" ? "Which way should we go?" : "Continue through " + label + ".", speaker: "Guide", range: dialogueRange, choices: [] }],
    }));
    const organizedRoutes = [];
    for (const [from, target] of [[0, "guide"], [0, "market"], [0, "dock"], [1, "collect"], [1, "listen"], [1, "wait"], [2, "wait"], [3, "listen"], [4, "departure"], [5, "departure"], [6, "departure"], [0, "departure"], [7, "arrival"]]) {
      const choices = organizedSections[from].lines[0].choices;
      organizedRoutes.push({ section: from, line: 0, choice: choices.length, target, kind: "choice", range: dialogueRange });
      choices.push({ id: organizedSections[from].label + "." + target, text: "Go to " + target });
    }
    const organizedDialogue = { sections: organizedSections, routes: organizedRoutes };
    await load(dialoguePreviewHtml(panel.webview, "file:///organized.tdialogue", organizedDialogue), "Dialogue Preview");
    await waitFor(() => evaluate("document.querySelectorAll('.dialogue-node').length === 8 && document.querySelectorAll('.dialogue-route-path').length === 13"), "ranked branching dialogue");
    await evaluate("document.getElementById('dialogue-zoom-fit').click(); document.querySelector('.map-header').scrollIntoView({block:'start'})");
    await screenshot("dialogue-organized-connectors");
    await evaluate("document.getElementById('graph-toggle-tools').click()");
    assert.equal(await evaluate("document.querySelectorAll('.writing-route').length"), 4, "writing view shows outgoing choices");
    await evaluate("document.querySelector('.writing-route').click()");
    assert.equal(await evaluate("document.querySelector('.writing-choice-editor:not([hidden]) select').value"), "guide", "choice opens its inline destination editor");
    assert.equal(await evaluate("document.activeElement === document.querySelector('.writing-choice-editor:not([hidden]) textarea')"), true, "choice editor focuses the text");
    const longDialogue = {
      sections: Array.from({ length: 24 }, (_, index) => ({
        label: "section_" + index, range: dialogueRange,
        wait: index < 23 ? 1 : undefined,
        lines: index < 23 ? [] : [{ text: "Farewell", end: true, range: dialogueRange }],
      })),
      routes: Array.from({ length: 23 }, (_, index) => ({
        section: index, target: "section_" + (index + 1), kind: "wait", range: dialogueRange,
      })),
    };
    await load(dialoguePreviewHtml(panel.webview, "file:///long.tdialogue", longDialogue), "Dialogue Preview");
    await waitFor(() => evaluate("document.querySelectorAll('.dialogue-node').length === 24 && document.getElementById('dialogue-zoom-level').textContent === '75%'"), "large conversation opens at readable zoom");
    await evaluate("document.getElementById('dialogue-zoom-fit').click()");
    await waitFor(() => evaluate(`(() => {
      const map = document.getElementById("dialogue-graph-scroll").getBoundingClientRect();
      return [...document.querySelectorAll(".dialogue-node")].every(node => {
        const card = node.getBoundingClientRect();
        return card.left >= map.left - 1 && card.right <= map.right + 1 &&
          card.top >= map.top - 1 && card.bottom <= map.bottom + 1;
      });
    })()`), "fit includes every section even below 25% zoom");
    await load(dialoguePreviewHtml(panel.webview, "file:///arrival.tdialogue", dialogue), "Dialogue Preview");
    assert.equal(await evaluate("document.querySelector('.dialogue-map').open"), true, "another dialogue opens in Flow");
    await focusDialogue();
    assert.equal(await evaluate("document.querySelector('.speech').textContent.includes('%{name}')"), true);
    await evaluate("document.querySelector('main [data-source]').focus()");
    assert.equal(await evaluate("document.activeElement.classList.contains('source')"), true);
    await evaluate("document.activeElement.click()");
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === "file:///arrival.tdialogue"), "dialogue source navigation");
    const mockContext = { context: { ready: true }, args: { name: "Ada" } };
    const formattedMock = JSON.stringify(mockContext, null, 2);
    await evaluate(`document.getElementById("mock-context").value = ${JSON.stringify(JSON.stringify(mockContext))}; document.getElementById("mock-context").dispatchEvent(new Event("input")); document.getElementById("apply-mock").click()`);
    await waitFor(() => messages.some(message => message.command === "applyMock" && message.text === formattedMock), "explicit formatted mock application");
    assert.equal(await evaluate("document.getElementById('mock-context').value"), formattedMock);
    const mockDialogue = { ...dialogue, mock: {
      conditions: [{ section: 0, line: 0, choice: 0, kind: "visibility", value: true, range: dialogueRange }],
      text: { texts: [{ section: 0, line: 0, choice: null, kind: "line", value: "Welcome, Ada.", range: dialogueRange }] },
    } };
    await load(dialoguePreviewHtml(panel.webview, "file:///arrival.tdialogue", mockDialogue, undefined, { draft: formattedMock, applied: formattedMock }), "Dialogue Preview");
    assert.equal(await evaluate("document.body.textContent.includes('Mock visibility: true')"), true);
    assert.equal(await evaluate("document.querySelector('.mock-value').textContent"), "Welcome, Ada.");
    await evaluate("document.querySelector('.utterance-copy .text-details summary').focus(); document.activeElement.click()");
    assert.equal(await evaluate("document.querySelector('.utterance-copy .text-details').open"), true);
    assert.equal(await evaluate("document.querySelector('.authored').textContent"), "Welcome, %{name}.");
    assert.equal(await evaluate("document.getElementById('mock-context').value.includes('ready')"), true);
    await evaluate("document.getElementById('clear-mock').click()");
    await waitFor(() => messages.some(message => message.command === "clearMock"), "clear mock controls");
    await screenshot("dialogue-preview");
    await workbench.send("Emulation.setDeviceMetricsOverride", { width: 360, height: 740, deviceScaleFactor: 1, mobile: false });
    assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true, "dialogue fits narrow pane");
    await screenshot("dialogue-preview-narrow");
    await workbench.send("Emulation.clearDeviceMetricsOverride");

    await load(dialoguePreviewHtml(panel.webview, "file:///arrival.tdialogue", null, "Reading dialogue…"), "Dialogue Preview");
    assert.equal(await evaluate("document.querySelector('#conversation-reader [role=status]').textContent"), "Reading dialogue…");
    await load(dialoguePreviewHtml(panel.webview, "file:///arrival.tdialogue", { sections: [], routes: [] }), "Dialogue Preview");
    assert.equal(await evaluate("document.querySelector('main').textContent.includes('No dialogue sections')"), true);
    const brokenText = { ...dialogue, mock: { conditions: [], text: { texts: [], bindingError: { message: "missing dialogue binding", range: dialogueRange } } } };
    await load(dialoguePreviewHtml(panel.webview, "file:///arrival.tdialogue", brokenText), "Dialogue Preview");
    assert.equal(await evaluate("Array.from(document.querySelectorAll('.error')).some(error => error.textContent.includes('missing dialogue binding'))"), true);
    assert.equal(await evaluate("document.querySelector('.speech').textContent.includes('%{name}')"), true);
    await screenshot("dialogue-preview-binding-error");
    const limitedText = { ...dialogue, mock: { conditions: [], text: { texts: [], truncated: true } } };
    await load(dialoguePreviewHtml(panel.webview, "file:///arrival.tdialogue", limitedText), "Dialogue Preview");
    assert.equal(await evaluate("document.querySelector('main').textContent.includes('Authored text (preview limit)')"), true);
    const readingDialogue = {
      sections: [
        { label: "harbor", range: dialogueRange, lines: [
          { speaker: "Mara", text: "The ferry leaves at dawn. Have you decided where you are going?", range: dialogueRange },
          { speaker: "You", text: "North, if the weather holds.", range: dialogueRange },
          { speaker: "Mara", text: "Then take the lantern. The coast can be difficult to recognize in the fog.", range: dialogueRange,
            choices: [{ text: "Tell me about the northern route." }, { text: "I am ready to leave." }] },
        ] },
        { label: "north_route", range: dialogueRange, lines: [{ speaker: "Mara", text: "Follow the lights along the shore.", range: dialogueRange }] },
        { label: "depart", range: dialogueRange, lines: [{ text: "The ferry pulls away from the harbor.", range: dialogueRange, end: true }] },
      ],
      routes: [
        { section: 0, line: 2, choice: 0, target: "north_route", kind: "choice", range: dialogueRange },
        { section: 0, line: 2, choice: 1, target: "depart", kind: "choice", range: dialogueRange },
        { section: 1, target: "harbor", kind: "wait", range: dialogueRange },
      ],
    };
    readingDialogue.sections[0].lines[0].character = { name: "Mara", portrait: "mara" };
    readingDialogue.sections[0].lines[1].character = { name: "You", portrait: "assets/portraits/ivo.png" };
    readingDialogue.sections[0].lines[2].character = { name: "Mara", portrait: "mara.happy", expression: "happy" };
    readingDialogue.sections[0].lines[0].rich = [
      { text: "The ferry leaves at ", marks: [] },
      { text: "dawn", marks: ["em", "style:underline"] },
      { text: ". Have you decided where you are going?", marks: [] },
      { text: "", marks: [], annotation: "Pause 0.2s" },
    ];
    readingDialogue.sections[0].lines[2].choices[0].rich = [{ text: "Tell me about the northern route.", marks: ["style:thought"] }];
    await loadPortraits(readingDialogue, path.resolve(__dirname, "../../../../examples/dialogue/showcase/src"), {
      mara: "assets/portraits/mara.png", "mara.happy": "assets/portraits/mara.happy.png",
    });
    await load(dialoguePreviewHtml(panel.webview, "file:///harbor.tdialogue", readingDialogue), "Dialogue Preview");
    await focusDialogue();
    await waitFor(() => evaluate("Array.from(document.querySelectorAll('img.portrait')).every(image => image.complete && image.naturalWidth > 0)"), "decoded dialogue portraits");
    assert.equal(await evaluate("document.querySelectorAll('img.portrait').length"), 3);
    assert.equal(await evaluate("document.querySelector('.speech strong .rich-underline').textContent"), "dawn");
    assert.equal(await evaluate("document.querySelector('.rich-annotation').textContent"), "Pause 0.2s");

    assert.equal(await evaluate("document.querySelector('.mock-controls').open"), false);
    assert.deepEqual(await evaluate("Array.from(document.querySelectorAll('.dialogue-turn')).map(el => el.className)"), [
      "dialogue-turn speaker-0", "dialogue-turn speaker-1", "dialogue-turn speaker-0", "dialogue-turn speaker-0",
    ]);
    assert.equal(await evaluate("document.querySelector('.reply .route-destination .reply-text').textContent"), "Tell me about the northern route.", "choice prose is the navigation target");
    assert.equal(await evaluate("document.querySelector('.route-details').open"), false, "route metadata is disclosed on demand");
    await evaluate("document.getElementById('toggle-outline').click()");
    assert.equal(await evaluate("document.querySelector('.reader-layout').classList.contains('outline-closed')"), true);
    assert.equal(await evaluate("getComputedStyle(document.querySelector('.section-picker')).display !== 'none'"), true, "collapsed outline retains section navigation");
    await load(dialoguePreviewHtml(panel.webview, "file:///harbor.tdialogue", readingDialogue), "Dialogue Preview");
    assert.equal(await evaluate("document.getElementById('toggle-outline').getAttribute('aria-expanded')"), "false", "outline preference survives refresh");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    await vscode.commands.executeCommand("notifications.clearAll");
    await screenshot("dialogue-reader-focused");
    await evaluate("document.getElementById('toggle-outline').click()");
    await screenshot("dialogue-reader-dark");
    await evaluate("document.querySelector('.conversation-section:not([hidden]) .replies').scrollIntoView({block:'end'})");
    await screenshot("dialogue-reader-branches");
    await evaluate("window.scrollTo(0, 0)");
    await evaluate("(() => { const filter = document.getElementById('section-filter'); filter.value = 'north'; filter.dispatchEvent(new Event('input')); })()");
    assert.equal(await evaluate("document.getElementById('section-filter-count').textContent"), "1 / 3", "outline filters by section name");
    assert.equal(await evaluate("document.querySelectorAll('.section-item:not([hidden])').length"), 1);
    await evaluate("document.querySelector('main [data-follow=\"1\"]').click()");
    await load(dialoguePreviewHtml(panel.webview, "file:///harbor.tdialogue", readingDialogue), "Dialogue Preview");
    await waitFor(() => evaluate("Array.from(document.querySelectorAll('img.portrait')).every(image => image.complete && image.naturalWidth > 0)"), "decoded dialogue portraits");
    assert.equal(await evaluate("document.querySelectorAll('img.portrait').length"), 3);
    assert.equal(await evaluate("document.querySelector('.speech strong .rich-underline').textContent"), "dawn");
    assert.equal(await evaluate("document.querySelector('.rich-annotation').textContent"), "Pause 0.2s");

    assert.equal(await evaluate("document.querySelector('[data-section=\"1\"]').hidden"), false, "reader selection survives refresh");
    assert.equal(await evaluate("document.getElementById('section-filter').value"), "north", "outline filter survives refresh");
    await evaluate("(() => { const filter = document.getElementById('section-filter'); filter.value = ''; filter.dispatchEvent(new Event('input')); })()");
    assert.equal(await evaluate("document.querySelectorAll('.section-item:not([hidden])').length"), 3);
    await evaluate("document.getElementById('reader-back').click()");
    await graphOnly();
    await waitFor(() => evaluate("document.querySelectorAll('.dialogue-node .node-excerpt').length === 5"), "rich dialogue map cards");
    assert.equal(await evaluate("document.querySelectorAll('.dialogue-node .node-route').length"), 3, "each drawable authored route has a card row");
    assert.match(await evaluate("document.querySelector('.dialogue-node .node-route').textContent"), /Tell me about the northern route/);
    assert.equal(await evaluate("document.querySelector('.node-excerpt strong .rich-underline').textContent"), "dawn", "card excerpts preserve nested rich styles");
    assert.equal(await evaluate("getComputedStyle(document.querySelector('.node-route .rich-thought')).fontStyle"), "italic", "choice rows display rich styles");
    assert.equal(await evaluate("document.querySelector('.node-route .rich-thought').textContent"), "Tell me about the northern route.");
    assert.equal(await evaluate("document.querySelector('.node-excerpt .rich-annotation')"), null, "timing annotations remain in the reader");
    assert.equal(await evaluate("document.querySelector('.reader-layout').classList.contains('map-only')"), true, "map is the primary Flow surface");
    await evaluate("document.getElementById('dialogue-zoom-fit').click()");
    await waitFor(() => evaluate("Number.isFinite(vscode.getState().dialogueMap.viewport?.zoom)"), "fit conversation map");
    await screenshot("dialogue-flow-rich");
    await evaluate("document.querySelector('.dialogue-node .node-route').click()");
    assert.equal(await evaluate("document.querySelector('[data-section=\"1\"]').hidden"), false, "card choice opens its destination");
    await evaluate("document.getElementById('dialogue-locate').click()");
    await waitFor(() => evaluate("(() => { const map = document.getElementById('dialogue-graph-scroll').getBoundingClientRect(); const selected = document.querySelector('.dialogue-node[data-active=true]').getBoundingClientRect(); return Math.abs((selected.left + selected.right - map.left - map.right) / 2) < 3; })()"), "locate selected section");
    await evaluate("document.getElementById('flow-reader').click()");
    assert.equal(await evaluate("document.getElementById('flow-reader').getAttribute('aria-pressed')"), "true");
    assert.equal(await evaluate("getComputedStyle(document.getElementById('conversation-reader')).display !== 'none'"), true);
    const initialWidth = await evaluate("vscode.getState().dialogueReader.panelWidth");
    await evaluate("document.getElementById('dialogue-splitter').dispatchEvent(new KeyboardEvent('keydown', {key:'ArrowLeft', bubbles:true}))");
    assert.equal(await evaluate("vscode.getState().dialogueReader.panelWidth"), initialWidth + 3, "resize changes persisted panel width");
    if (await evaluate("!document.getElementById('dialogue-splitter').hidden")) {
      const origin = await workbench.evaluate(`(() => {
        const frame = [...document.querySelectorAll("iframe")].find(frame => frame.src.startsWith("vscode-webview:") && frame.clientWidth);
        const box = frame.getBoundingClientRect();
        return [box.x, box.y];
      })()`);
      const point = await evaluate(`(() => {
        const box = document.getElementById("dialogue-splitter").getBoundingClientRect();
        return [box.left + box.width / 2, box.top + box.height / 2];
      })()`);
      const [x, y] = [origin[0] + point[0], origin[1] + point[1]];
      await workbench.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
      await workbench.send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", buttons: 1, clickCount: 1 });
      await workbench.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x - 38, y, button: "left", buttons: 1 });
      await workbench.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: x - 38, y, button: "left", buttons: 0, clickCount: 1 });
      await waitFor(async () => await evaluate("vscode.getState().dialogueReader.panelWidth") > initialWidth + 3, "pointer drag resizes the dialogue panel");
    }
    const resizedWidth = await evaluate("vscode.getState().dialogueReader.panelWidth");


    await waitFor(() => evaluate("(() => { const map = document.getElementById('dialogue-graph-scroll').getBoundingClientRect(); const selected = document.querySelector('.dialogue-node[data-active=true]').getBoundingClientRect(); return Math.abs((selected.left + selected.right - map.left - map.right) / 2) < 3; })()"), "locate section after opening reader").catch(async error => {
      const geometry = await evaluate(`(() => { const map = document.getElementById("dialogue-graph-scroll"); const selected = document.querySelector(".dialogue-node[data-active=true]"); return { map: map.getBoundingClientRect().toJSON(), selected: selected.getBoundingClientRect().toJSON(), viewport: vscode.getState().dialogueMap.viewport, graphWidth: document.getElementById("dialogue-graph").clientWidth }; })()`);
      throw new Error(error.message + ": " + JSON.stringify(geometry));
    });
    await screenshot("dialogue-flow-reader");
    await load(dialoguePreviewHtml(panel.webview, "file:///harbor.tdialogue", readingDialogue), "Dialogue Preview");
    await waitFor(() => evaluate("document.querySelectorAll('.dialogue-node').length === 3"), "flow card refresh");
    assert.equal(await evaluate("document.getElementById('flow-reader').getAttribute('aria-pressed')"), "true", "reader visibility survives refresh");
    assert.equal(await evaluate("vscode.getState().dialogueReader.panelWidth"), resizedWidth, "panel size survives refresh");
    await evaluate("document.getElementById('reader-back').click()");
    await focusDialogue();
    for (const [theme, className] of [["Light Modern", "vscode-light"], ["Default High Contrast", "vscode-high-contrast"], ["Default High Contrast Light", "vscode-high-contrast-light"]]) {
      await vscode.workspace.getConfiguration("workbench").update("colorTheme", theme, vscode.ConfigurationTarget.Global);
      await waitFor(() => evaluate(`document.body.classList.contains(${JSON.stringify(className)})`), "dialogue theme update");
      await screenshot("dialogue-reader-" + className);
    }
    await vscode.workspace.getConfiguration("workbench").update("colorTheme", "Default Dark Modern", vscode.ConfigurationTarget.Global);
    await workbench.send("Emulation.setDeviceMetricsOverride", { width: 360, height: 740, deviceScaleFactor: 1, mobile: false });
    assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true, "screenplay fits narrow pane");
    await waitFor(() => evaluate("document.getElementById('toggle-outline').getAttribute('aria-expanded') === 'false'"), "narrow outline collapses independently");
    await evaluate("document.querySelector('.conversation-section:not([hidden])').scrollIntoView()");
    await screenshot("dialogue-reader-narrow");
    await workbench.send("Emulation.clearDeviceMetricsOverride");
    await evaluate("for (let i = 0; i < 110; i++) { document.querySelector('main [data-follow=\"1\"]').click(); document.querySelector('main [data-follow=\"0\"]').click(); }");
    assert.equal(await evaluate("vscode.getState().dialogueReader.history.length"), 100, "walkthrough history is bounded");
    await load(dialoguePreviewHtml(panel.webview, "file:///harbor.tdialogue", { sections: readingDialogue.sections.slice(0, 1), routes: [] }), "Dialogue Preview");
    assert.equal(await evaluate("document.getElementById('reader-back').disabled"), true, "structural edits reset obsolete history");

    const largeDialogue = { sections: Array(201).fill(dialogue.sections[0]), routes: [] };
    await load(dialoguePreviewHtml(panel.webview, "file:///arrival.tdialogue", largeDialogue), "Dialogue Preview");
    assert.equal(await evaluate("document.querySelectorAll('.conversation-section').length"), 200);
    await graphOnly();
    await evaluate("const picker = document.getElementById('section-picker'); picker.value = '40'; picker.dispatchEvent(new Event('change'))");
    assert.equal(await evaluate("document.getElementById('flow-reader').getAttribute('aria-pressed')"), "true", "sections beyond the map limit remain readable");

    const badPortrait = { sections: [{ label: "broken-image", range: dialogueRange, lines: [{
      speaker: "Guide", text: "Still readable", range: dialogueRange,
      character: { name: "Guide", portrait: "broken.png", portraitUri: "data:image/png;base64,aW52YWxpZA==" },
    }] }], routes: [] };
    await load(dialoguePreviewHtml(panel.webview, "file:///broken-image.tdialogue", badPortrait), "Dialogue Preview");
    await waitFor(() => evaluate("document.querySelector('img.portrait').hidden && !document.querySelector('.portrait-fallback').hidden"), "unreadable portrait fallback");
    assert.equal(await evaluate("document.querySelector('.speech').textContent"), "Still readable");

    await load(localizationHtml(panel.webview, "localization-test-nonce"), "Tua Localization");
    await waitFor(() => messages.some(message => message.type === "ready"), "localization webview ready");
    await panel.webview.postMessage({ type: "page", page: { enabled: false, locales: [], total: 0, offset: 0, rows: [] } });
    await waitFor(() => evaluate("document.getElementById('summary').textContent.includes('Enable [i18n]')"), "disabled localization state");
    const localizationRange = { start: { line: 2, character: 4 }, end: { line: 2, character: 13 } };
    const localizationCell = (locale, status, preview) => ({ locale, status, preview, forms: [], placeholders: ["name"],
      uri: `file:///game/locales/${locale}.lua`, range: localizationRange });
    const localizationRows = Array.from({ length: 100 }, (_, index) => ({
      key: index === 0 ? "menu.play" : `menu.item${index}`,
      cells: [localizationCell("en", "translated", "Play %{name}"), localizationCell("fr", "fallback", "Play %{name}")],
    }));
    await panel.webview.postMessage({ type: "page", page: { enabled: true, locales: ["en", "fr"], total: 101, offset: 0, rows: localizationRows } });
    await waitFor(() => evaluate("document.querySelectorAll('#table tbody tr').length === 100"), "populated localization page");
    assert.equal(await evaluate("document.getElementById('range').textContent"), "1–100 of 101");
    assert.equal(await evaluate("document.querySelector('#sample-preview p').textContent"), "Play Ada", "source-text preview substitutes sample arguments");
    assert.equal(await evaluate("document.querySelector('#table tbody tr:first-child button').getAttribute('type')"), "button", "translation keys are keyboard buttons");
    await evaluate("(() => { const button = document.querySelector('#details button'); button.focus(); button.click(); })()");
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === "file:///game/locales/en.lua"), "catalog source navigation");
    assert.equal(await evaluate("document.activeElement.textContent"), "Open catalog entry", "source navigation remains keyboard focusable");
    const pageMessageCount = messages.filter(message => message.type === "page").length;
    await evaluate("document.getElementById('next').click()");
    await waitFor(() => messages.filter(message => message.type === "page").length > pageMessageCount, "localization next page request");
    assert.equal(messages.filter(message => message.type === "page").at(-1).offset, 100);
    await panel.webview.postMessage({ type: "page", page: { enabled: true, locales: ["en", "fr"], total: 101, offset: 100,
      rows: [{ key: "menu.quit", cells: [localizationCell("en", "translated", "Quit"), localizationCell("fr", "missing", null)] }] } });
    await waitFor(() => evaluate("document.getElementById('range').textContent === '101–101 of 101'"), "second localization page");
    assert.equal(await evaluate("document.getElementById('next').disabled"), true);
    const searchMessageCount = messages.filter(message => message.type === "search").length;
    await evaluate("(() => { const input = document.getElementById('search'); input.value = 'menu.play'; input.dispatchEvent(new Event('input')); })()");
    await waitFor(() => messages.filter(message => message.type === "search").length > searchMessageCount, "localization search request");
    assert.equal(messages.filter(message => message.type === "search").at(-1).value, "menu.play");
    await panel.webview.postMessage({ type: "page", page: { enabled: true, locales: ["en", "fr"], total: 0, offset: 0, rows: [] } });
    await waitFor(() => evaluate("document.getElementById('selected').textContent === 'No matching key'"), "empty localization search");
    assert.equal(await evaluate("document.getElementById('range').textContent"), "No keys");
    await panel.webview.postMessage({ type: "error", message: "Catalog request failed" });
    await waitFor(() => evaluate("document.getElementById('summary').textContent === 'Catalog request failed'"), "localization request error");
    const refreshMessageCount = messages.filter(message => message.type === "refresh").length;
    await evaluate("document.getElementById('refresh').click()");
    await waitFor(() => messages.filter(message => message.type === "refresh").length > refreshMessageCount, "localization retry request");
    await panel.webview.postMessage({ type: "page", page: { enabled: true, locales: ["en", "fr"], total: 1, offset: 0,
      rows: [{ key: "menu.play", cells: [localizationCell("en", "translated", "Play"), localizationCell("fr", "translated", "Jouer")] }] } });
    await waitFor(() => evaluate("document.getElementById('summary').textContent === '1 key · 2 locales'"), "localization recovery");
    await workbench.send("Emulation.setDeviceMetricsOverride", { width: 640, height: 900, deviceScaleFactor: 1, mobile: false });
    await waitFor(() => workbench.evaluate("window.innerWidth <= 640"), "narrow localization viewport");
    const localizationWidths = await evaluate("({ viewport: window.innerWidth, document: document.documentElement.scrollWidth, coverage: document.querySelector('.layout > section').scrollWidth, table: document.getElementById('table').scrollWidth, tableWrap: document.querySelector('.table-wrap').clientWidth })");
    assert(localizationWidths.document <= localizationWidths.viewport + 1,
      "localization view fits a narrow editor while the coverage table scrolls inside its pane: " + JSON.stringify(localizationWidths));
    await screenshot("localization-narrow");
    await workbench.send("Emulation.clearDeviceMetricsOverride");
    const svg = require("../../src/localization/production-exports").graphSvg({ nodes: [{ id: "a", section: "Start", path: "scene.tdialogue" }, { id: "b", section: "End", path: "scene.tdialogue" }], edges: [{ from: "a", to: "b", label: "Go", kind: "choice" }] });
    await panel.webview.postMessage({ type: "rasterize", id: "graph-export-test", svg: Buffer.from(svg).toString("base64") });
    const raster = await waitFor(() => messages.find(message => message.type === "rasterized" && message.id === "graph-export-test"), "PNG graph export");
    assert.equal(raster.error, undefined);
    assert.equal(Buffer.from(raster.data, "base64").subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
    const draftPage = (root, exact) => ({
      type: "page", page: { root, enabled: true, locales: ["en"], total: 1, offset: 0,
        rows: [{ key: "menu.play", cells: [{ ...localizationCell("en", "translated", exact), exact, editable: true }] }] },
    });
    const typeDraft = value => evaluate(`(() => {
      const field = document.querySelector('#details textarea');
      field.value = ${JSON.stringify(value)};
      field.focus();
      field.setSelectionRange(field.value.length, field.value.length);
      field.dispatchEvent(new Event('input'));
    })()`);
    const saveDraft = async () => {
      const count = messages.filter(message => message.type === "save").length;
      await evaluate("document.querySelector('#details button.primary').click()");
      await waitFor(() => messages.filter(message => message.type === "save").length > count, "translation save operation");
      return messages.filter(message => message.type === "save").at(-1);
    };
    const acknowledge = message => panel.webview.postMessage({ type: "saved", root: message.root,
      operation: message.operation, key: message.change.key, locale: message.change.locale });
    await panel.webview.postMessage(draftPage("file:///game", "Old"));
    await waitFor(() => evaluate("document.querySelector('#details textarea')?.value === 'Old'"), "editable translation");
    await typeDraft("First");
    const firstSave = await saveDraft();
    assert.equal(await evaluate("document.querySelector('#details button.primary').disabled"), true);
    await typeDraft("Second");
    await acknowledge(firstSave);
    await panel.webview.postMessage(draftPage("file:///game", "First"));
    await waitFor(() => evaluate("document.querySelector('#details textarea')?.value === 'Second' && !document.querySelector('#details button.primary').disabled"), "later draft survives save");
    assert.equal(await evaluate("document.activeElement === document.querySelector('#details textarea') && document.activeElement.selectionStart === 'Second'.length"), true);
    const secondSave = await saveDraft();
    assert.equal(secondSave.change.expected, "First");
    assert.equal(secondSave.change.value, "Second");
    await panel.webview.postMessage(draftPage("file:///other", "Other"));
    await waitFor(() => evaluate("document.querySelector('#details textarea')?.value === 'Other'"), "different localization project");
    await typeDraft("Other draft");
    await acknowledge(secondSave);
    await panel.webview.postMessage(draftPage("file:///other", "Other"));
    await waitFor(() => evaluate("document.querySelector('#details textarea')?.value === 'Other draft'"), "late acknowledgement preserves another project's draft");
    await panel.webview.postMessage(draftPage("file:///plural", { other: "Many", one: "One" }));
    await waitFor(() => evaluate("document.querySelector('#details textarea[aria-label=other]')?.value === 'Many'"), "plural translation draft");
    await typeDraft("Several");
    const pluralSave = await saveDraft();
    await typeDraft("Some");
    await acknowledge(pluralSave);
    await panel.webview.postMessage(draftPage("file:///plural", { one: "One", other: "Several" }));
    await waitFor(() => evaluate("document.querySelector('#details textarea[aria-label=other]')?.value === 'Some' && !document.querySelector('#details button.primary').disabled"), "plural save rebase tolerates reordered categories");
    const emptyExplorers = [
      ["Module Graph", moduleGraphHtml(panel.webview, { analysisRevision: 1, modules: [], edges: [], cycles: [] }), "#filter"],
      ["ECS Explorer", ecsExplorerHtml(panel.webview, { analysisRevision: 1, components: [], systems: [], queries: [], insights: [] }), "#filter"],
      ["Object Pool Explorer", objectPoolExplorerHtml(panel.webview, { analysisRevision: 1, pools: [], operations: [], insights: [] }), "#filter"],
      ["Signal Graph", signalGraphHtml(panel.webview, { events: [] }), "#event-filter"],
      ["Server Health", serverHealthHtml(panel.webview, serverHealthViewModel({ revision: 1 })), "#reload"],
    ];
    for (const [title, html, focusSelector] of emptyExplorers) {
      await load(html, title);
      await waitFor(() => evaluate(`Boolean(document.querySelector(${JSON.stringify(focusSelector)}))`), `${title} controls`);
      await workbench.send("Emulation.setDeviceMetricsOverride", { width: 640, height: 900, deviceScaleFactor: 1, mobile: false });
      await waitFor(() => workbench.evaluate("window.innerWidth <= 640"), `${title} narrow viewport`);
      const widths = await evaluate("({ viewport: window.innerWidth, document: document.documentElement.scrollWidth, toolbar: document.querySelector('.toolbar')?.scrollWidth, graph: document.querySelector('.graph')?.scrollWidth })");
      assert(widths.document <= widths.viewport + 1, `${title} should fit a narrow editor: ${JSON.stringify(widths)}`);
      if (title === "Signal Graph") {
        const emptyBounds = await evaluate("(() => { const empty = document.querySelector('.graph-scroll .empty')?.getBoundingClientRect(); const scroll = document.getElementById('graph-scroll')?.getBoundingClientRect(); return empty && {left:empty.left,width:empty.width,viewport:window.innerWidth,scrollLeft:scroll?.left,scrollWidth:scroll?.width}; })()");
        assert(emptyBounds && emptyBounds.left >= 0 && emptyBounds.left < emptyBounds.viewport && emptyBounds.width <= emptyBounds.viewport,
          "the signal empty state must be visible without horizontal scrolling: " + JSON.stringify(emptyBounds));
      }
      if (title === "Module Graph") {
        assert.equal(await evaluate("(() => { const segments = document.querySelector('.segments'); return window.innerWidth >= 650 || segments.scrollWidth <= segments.clientWidth + 1; })()"), true,
          "module filters must wrap instead of scrolling when the webview is narrow");
      }
      if (title === "Server Health") {
        assert.equal(await evaluate("document.querySelector('.diagnosis h2').textContent"),
          "No request timings captured yet", "unmeasured latency must not appear as zero milliseconds");
      }
      await screenshot(title.toLowerCase().replaceAll(" ", "-") + "-narrow");
      await workbench.send("Emulation.clearDeviceMetricsOverride");
    }
    await load(serverHealthHtml(panel.webview, serverHealthViewModel({ revision: 2,
      latency: { recentCount: 12, p95Ms: 40, methods: [
        { method: "textDocument/hover", count: 6, p95Ms: 18, maxMs: 20 },
        { method: "textDocument/completion", count: 6, p95Ms: 63, maxMs: 70 },
      ] },
    })), "Server Health");
    assert.equal(await evaluate("document.querySelector('.diagnosis h2').textContent"), "Highest sampled p95: textDocument/completion");
    assert.equal(await evaluate("document.querySelector('.diagnosis p').textContent.includes('not visible editor delay')"), true, "server timing is distinguished from editor paint");
    assert.equal(await evaluate("document.querySelector('.tables article:last-child tbody tr:first-child td').textContent"), "textDocument/completion", "latency table prioritizes the slowest sampled method");
    for (const [title, createHtml, filterSelector, modeSelector] of [
      ["ECS Explorer", revision => ecsExplorerHtml(panel.webview, { analysisRevision: revision, components: [], systems: [], queries: [], insights: [] }), "#filter", '[data-mode="systems"]'],
      ["Object Pool Explorer", revision => objectPoolExplorerHtml(panel.webview, { analysisRevision: revision, pools: [], operations: [], insights: [] }), "#filter", '[data-mode="operations"]'],
      ["Module Graph", revision => moduleGraphHtml(panel.webview, { analysisRevision: revision, modules: [], edges: [], cycles: [] }), "#filter", '[data-mode="roots"]'],
      ["Signal Graph", revision => signalGraphHtml(panel.webview, { analysisRevision: revision, events: [] }), "#event-filter", '[data-mode="listeners"]'],
    ]) {
      await load(createHtml(2), title);
      await evaluate(`(() => { const filter = document.querySelector(${JSON.stringify(filterSelector)}); filter.value = "player"; filter.dispatchEvent(new Event("input")); document.querySelector(${JSON.stringify(modeSelector)}).click(); })()`);
      if (title === "Module Graph" || title === "Signal Graph") {
        await evaluate("document.getElementById('zoom-in').click()");
        await waitFor(() => evaluate("document.getElementById('zoom-level').textContent === '120%'"), title + " zoom in");
      }
      await load(createHtml(3), title);
      assert.equal(await evaluate(`document.querySelector(${JSON.stringify(filterSelector)}).value`), "player", `${title} preserves filtering after refresh`);
      assert.equal(await evaluate(`document.querySelector(${JSON.stringify(modeSelector)}).classList.contains("active")`), true, `${title} preserves mode after refresh`);
      if (title === "Module Graph") assert.equal(await evaluate("document.getElementById('zoom-level').textContent"), "120%", "module graph preserves zoom after refresh");
      if (title === "Signal Graph") assert.equal(await evaluate("document.getElementById('zoom-level').textContent"), "120%", "signal graph preserves zoom after refresh");
    }
    const moduleNode = (name, root = false) => ({
      uri: "file:///modules/" + name + ".tua", file: name + ".tua", sourceKind: "tua", root,
      dependencyCount: root ? 1 : 0, reverseDependencyCount: root ? 0 : 1,
      unresolvedDependencyCount: 0, exports: [], inCycle: false,
    });
    const mainModule = moduleNode("main", true);
    const importedModule = moduleNode("player");
    const moduleModel = {
      analysisRevision: 4, focusUri: mainModule.uri, initialTab: "overview",
      modules: [mainModule, importedModule], cycles: [],
      edges: [{ id: "edge:0", sourceUri: mainModule.uri, sourceFile: mainModule.file,
        specifier: "player", kind: "require", range,
        resolution: { status: "resolved", targetUri: importedModule.uri, targetFile: importedModule.file } }],
    };
    await load(moduleGraphHtml(panel.webview, moduleModel), "Module Graph");
    await waitFor(() => evaluate("document.querySelectorAll('.module-node').length === 2 && document.querySelectorAll('path.connection').length === 1"), "populated module graph");
    await evaluate("document.querySelector('[data-module-uri=\"file:///modules/player.tua\"]').click()");
    assert.equal(await evaluate("document.querySelector('.module-node.selected')?.dataset.moduleUri"), importedModule.uri);
    await evaluate("document.querySelector('.module-node.selected').dispatchEvent(new MouseEvent('dblclick', { bubbles:true }))");
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === importedModule.uri), "module graph source navigation");
    await evaluate("document.querySelector('path.connection-hit').dispatchEvent(new MouseEvent('click', {bubbles:true}))");
    assert.equal(await evaluate("document.querySelector('.module-node.selected')?.dataset.moduleUri"), mainModule.uri);
    assert.equal(await evaluate("document.querySelector('.tab.active')?.textContent"), "Dependencies", "wire selection opens the importing module's dependency list");
    await evaluate("document.querySelector('path.connection-hit').dispatchEvent(new MouseEvent('dblclick', {bubbles:true}))");
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === mainModule.uri && message.range?.start?.line === range.start.line), "module wire source navigation");
    await screenshot("module-graph-populated");
    const manyModules = Array.from({ length: 320 }, (_, index) => moduleNode("module" + index, true));
    await load(moduleGraphHtml(panel.webview, { analysisRevision: 5, modules: manyModules, edges: [], cycles: [] }), "Module Graph");
    await waitFor(() => evaluate("document.querySelectorAll('.module-node').length > 0 && document.querySelectorAll('.module-node').length < 320"), "large module graph viewport culling");
    await evaluate("(() => { const filter = document.getElementById('filter'); filter.value = 'module319.tua'; filter.dispatchEvent(new Event('input')); })()");
    await waitFor(() => evaluate("document.querySelectorAll('.module-node').length === 1 && document.querySelector('.module-node').dataset.moduleUri.endsWith('/module319.tua')"), "offscreen module remains discoverable by filtering");
    const projectSignalView = (workspaceKey, name) => ({
      ...signalGraphViewModel({ events: [{
        id: name, name, bus: "Events", busUri: `file:///${workspaceKey}/events.tua`,
        calls: [{ uri: `file:///${workspaceKey}/events.tua`, role: "emit", method: "emit", range }],
      }] }),
      workspaceKey,
    });
    await load(signalGraphHtml(panel.webview, projectSignalView("one", "enemy.hit")), "Signal Graph");
    await evaluate('(() => { document.querySelector("[data-mode=all]").click(); const filter = document.querySelector("#event-filter"); filter.value = "enemy"; filter.dispatchEvent(new Event("input")); })()');
    await load(signalGraphHtml(panel.webview, projectSignalView("two", "player.hit")), "Signal Graph");
    assert.equal(await evaluate('document.querySelector("#event-filter").value'), "", "Signal Graph clears a filter from another project");
    assert.equal(await evaluate('document.querySelector(".node.event strong")?.textContent'), "player.hit", "Signal Graph shows the new project's event");
    await load(ecsExplorerHtml(panel.webview, { analysisRevision: 4, focusUri: "file:///one.tua", components: [], systems: [], queries: [], insights: [] }), "ECS Explorer");
    await evaluate('document.querySelector("#filter").value = "old file"; document.querySelector("#filter").dispatchEvent(new Event("input"))');
    await load(ecsExplorerHtml(panel.webview, { analysisRevision: 5, focusUri: "file:///two.tua", components: [], systems: [], queries: [], insights: [] }), "ECS Explorer");
    assert.equal(await evaluate('document.querySelector("#filter").value'), "", "ECS filtering resets when focus moves to another file");
    const ecsView = ecsExplorerViewModel({ analysisRevision: 6, graph: {
      components: [{ id: "position", uri: "file:///game/components.tua", range, localName: "Position", runtimeName: "Position", fields: [{ name: "x", type: "number", range }] }],
      systems: [{ id: "movement", uri: "file:///game/movement.tua", range, name: "Movement", components: [{ reference: "Position", componentId: "position", access: "write", range }] }],
      queries: [], insights: [],
    } }, "file:///game/components.tua");
    await load(ecsExplorerHtml(panel.webview, ecsView), "ECS Explorer");
    assert.equal(await evaluate('document.querySelector("#detail").textContent.includes("Movement")'), true, "component detail shows the related system");
    await evaluate('document.querySelector("#detail .detail-header button").click()');
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === "file:///game/components.tua"), "populated ECS source action");
    await screenshot("ecs-explorer-populated");
    await evaluate('document.querySelector("[data-related=systems]").click()');
    assert.equal(await evaluate('document.querySelector("[data-mode=systems]").classList.contains("active") && document.querySelector("#detail h2")?.textContent === "Movement"'), true, "component relationship opens its system in the explorer");
    await screenshot("ecs-relationship-system");
    await evaluate('document.querySelector("[data-related=components]").click()');
    assert.equal(await evaluate('document.querySelector("[data-mode=components]").classList.contains("active") && document.querySelector("#detail h2")?.textContent === "Position"'), true, "system relationship returns to its component");
    await evaluate('document.querySelector(".related-row .command-button").click()');
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === "file:///game/movement.tua"), "ECS relation retains direct source navigation");
    const focusedEcs = { ...ecsView, focusComponentName: "Position", components: [
      ecsView.components[0],
      { ...ecsView.components[0], id: "position-ui", uri: "file:///game/ui.tua" },
      { ...ecsView.components[0], id: "position-texture", runtimeName: "PositionTexture" },
    ] };
    await load(ecsExplorerHtml(panel.webview, focusedEcs), "ECS Explorer");
    assert.equal(await evaluate('document.querySelector("#filter").value'), "position");
    assert.equal(await evaluate('document.querySelectorAll(".list-row").length'), 2,
      "runtime component lookup keeps same-name declarations visible without guessing identity");
    const poolView = objectPoolExplorerViewModel({ analysisRevision: 7, graph: {
      pools: [{ id: "bullets", uri: "file:///game/pools.tua", range, name: "bullets", itemType: "Bullet" }],
      operations: [{ id: "take", uri: "file:///game/pools.tua", range, poolId: "bullets", poolName: "bullets", kind: "acquire", itemName: "bullet" }],
      insights: [],
    } }, "file:///game/pools.tua");
    await load(objectPoolExplorerHtml(panel.webview, poolView), "Object Pool Explorer");
    assert.equal(await evaluate('document.querySelector("#detail").textContent.includes("Bullet") && document.querySelector("#detail").textContent.includes("acquire")'), true, "pool detail shows item type and lifecycle");
    await evaluate('document.querySelector("#detail .detail-header button").click()');
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === "file:///game/pools.tua"), "populated pool source action");
    await screenshot("object-pool-explorer-populated");
    const signalView = signalGraphViewModel({ events: [{
      id: "hit", name: "enemy.hit", bus: "EnemyEvents", busUri: "file:///game/events.tua",
      resolvedPayload: [{ name: "damage", type: "number" }], schemaConflict: false,
      calls: [
        { uri: "file:///game/events.tua", receiver: "EnemyEvents", method: "declare", role: "declaration", range, payload: [{ name: "damage", type: "number" }] },
        { uri: "file:///game/combat.tua", receiver: "EnemyEvents", method: "on", role: "listener", range, payload: [{ name: "damage", type: "number" }] },
        { uri: "file:///game/enemy.tua", receiver: "EnemyEvents", method: "emit", role: "emit", range, inferredPayload: [{ name: "value1", type: "number" }] },
      ],
    }] });
    await load(signalGraphHtml(panel.webview, signalView), "Signal Graph");
    await evaluate('(() => { const filter = document.querySelector("#event-filter"); filter.value = ""; filter.dispatchEvent(new Event("input")); document.querySelector("[data-mode=all]").click(); })()');
    assert.equal(await evaluate('document.querySelectorAll(".call-row").length'), 3, "signal detail lists declaration, listener, and emit call");
    assert.equal(await evaluate('document.querySelectorAll(".role-legend span").length'), 3, "signal legend identifies the three visible role colors");
    assert.equal(await evaluate('(() => { const label = document.querySelector(".node.event strong"); return label.textContent === "enemy.hit" && label.getBoundingClientRect().width >= 50; })()'), true, "signal graph keeps the event name visible beside long bus metadata");
    await evaluate('document.querySelector(".call-row.role-emit").click()');
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === "file:///game/enemy.tua"), "populated signal source action");
    await screenshot("signal-graph-populated");
    const audioGraph = { systems: [{ uri: "file:///game/audio.tua", displayPath: "src/audio.tua", range: { start: { line: 4 } },
      buses: ["master"], cues: ["hit"], musicStates: ["combat"], layers: ["drums"], effects: [],
      cueItems: [{ id: "cue:hit", name: "hit", range: { start: { line: 6 } }, source: { kind: "asset", loader: "sound", assetPath: "assets/hit.ogg" }, assetUri: "file:///game/assets/hit.ogg", assetState: "present", properties: { bus: { kind: "string", value: "sfx" }, maxVoices: { kind: "number", value: "4" } } }],
      sceneItems: [{ id: "scene:combat", name: "combat", range: { start: { line: 10 } }, properties: { bpm: { kind: "number", value: "120" } }, layers: [{ id: "layer:drums", name: "drums", range: { start: { line: 11 } }, source: { kind: "asset", loader: "music", assetPath: "assets/drums.ogg" }, assetState: "present", assetUri: "file:///game/assets/drums.ogg", properties: {} }] },
        { id: "scene:quiet", name: "quiet", range: { start: { line: 14 } }, properties: { bpm: { kind: "number", value: "120" } }, layers: [{ id: "layer:pad", name: "pad", range: { start: { line: 15 } }, source: { kind: "asset", loader: "music", assetPath: "assets/pad.ogg" }, assetState: "present", assetUri: "file:///game/assets/pad.ogg", properties: {} }] }],
      busItems: [{ name: "sfx", properties: {} }], effectItems: [] }] };
    await load(audioExplorerHtml(panel.webview, audioGraph, [{ path: "assets/hit.ogg", assetUri: "file:///game/assets/hit.ogg", bpm: 120, confidence: 0.9,
      duration: 0.18, channels: 1, sampleRate: 44100, peak: 0.82, energy: [0.1, 0.8, 0.3, 0.05] }]), "Audio Workbench");
    await waitFor(() => evaluate("document.querySelectorAll('[data-uri]').length >= 4"), "audio source and asset actions");
    assert.equal(await evaluate('document.querySelector(".detail").textContent.includes("Cue voice limit") && document.querySelector(".detail").textContent.includes("assets/hit.ogg")'), true, "cue detail exposes authored source and voice policy");
    assert.equal(await evaluate('document.querySelector(".detail").textContent.includes("0.18 s") && document.querySelector(".energy[aria-label]") !== null'), true, "cue detail ties bounded analysis to its asset");
    assert.equal(await evaluate('document.querySelector("[data-play]").disabled'), false, "static asset cue can be auditioned");
    await evaluate("document.querySelector('[data-uri]').click()");
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.uri === "file:///game/audio.tua" && message.range?.start?.line === 4), "audio declaration navigation");
    await screenshot("audio-explorer");
    await load(audioExplorerHtml(panel.webview, audioGraph, [], { mode: "scenes", selectedId: "scene:combat", revision: 42 }), "Audio Workbench");
    assert.equal(await evaluate('document.querySelector(".detail").textContent.includes("Authored BPM") && document.querySelector(".detail").textContent.includes("drums")'), true, "music scene shows authored timing and layer ownership");
    assert.equal(await evaluate('document.querySelector("[data-play-scene]").disabled'), false, "static scene is auditionable");
    await evaluate('document.querySelector("#transition-quantize").value="bar"; document.querySelector("[data-transition]").click()');
    await waitFor(() => messages.some(message => message.command === "transition" && message.targetId === "scene:quiet" && message.quantize === "bar"), "scene transition action");
    await evaluate('document.querySelector(".layers button").click()');
    await waitFor(() => messages.some(message => message.command === "openLocation" && message.range?.start?.line === 11), "audio layer source navigation");
    await screenshot("audio-scenes");
    await workbench.send("Emulation.setDeviceMetricsOverride", { width: 640, height: 900, deviceScaleFactor: 1, mobile: false });
    await waitFor(() => workbench.evaluate("window.innerWidth <= 640"), "narrow audio viewport");
    assert.equal(await evaluate("document.documentElement.scrollWidth <= window.innerWidth + 1"), true, "audio explorer should fit a narrow editor");
    await screenshot("audio-explorer-narrow");
    await workbench.send("Emulation.clearDeviceMetricsOverride");
    const fontUri = vscode.Uri.file(path.join(__dirname, "../../../../examples/love/love-full/game/assets/sniglet.otf"));
    await load(fontPreviewHtml(panel.webview, fontUri), "sniglet.otf font preview");
    await waitFor(() => evaluate("document.getElementById('status').textContent === 'Font loaded'"), "font asset loaded in preview host");
    await evaluate("(() => { const input = document.getElementById('sample-text'); input.value = 'Quack & <Quack>'; input.dispatchEvent(new Event('input')); })()");
    assert.equal(await evaluate("document.querySelector('.sample-copy').textContent"), "Quack & <Quack>", "font sample renders game text as text");
    await screenshot("font-custom-sample");
    await load(fontPreviewHtml(panel.webview, fontUri), "sniglet.otf font preview");
    assert.equal(await evaluate("document.getElementById('sample-text').value"), "Quack & <Quack>", "font sample survives preview refresh");
    const mapRows = ["00000000000", ...Array(9).fill("01111111110"), "00000000000"];
    const sightRows = ["00000000000", ...Array(9).fill("01111000000"), "00000000000"];
    const mapOptions = { algorithm: "sidewinder", seed: 817, width: 11, height: 11, radius: 4 };
    await load(proceduralPreviewHtml(panel.webview, mapOptions, {
      ...mapOptions, map: mapRows, visible: sightRows, path: [{ x: 2, y: 2 }, { x: 3, y: 2 }],
    }, "Generated with the bundled Rot runtime."), "Procedural Map Preview");
    assert.equal(await evaluate("document.querySelectorAll('.cell').length"), 121, "map grid matches dimensions");
    assert.equal(await evaluate("document.querySelector('.summary').textContent.includes('1 step')"), true, "route length is visible");
    assert.equal(await evaluate("document.querySelector('.summary').textContent.includes('seed 817')"), true, "displayed data keeps its seed when controls are edited");
    await evaluate("document.querySelector('.cell[data-x=\"2\"][data-y=\"2\"]').click()");
    assert.equal(await evaluate("document.getElementById('cell-detail').textContent.includes('2, 2: floor')"), true, "cell detail includes coordinates and terrain");
    await evaluate("document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}))");
    assert.equal(await evaluate("document.activeElement.dataset.x"), "3", "arrow keys move map focus");
    const mapGenerateCount = messages.filter(message => message.command === "generate").length;
    await evaluate("document.querySelector('input[name=seed]').value='818';document.getElementById('controls').dispatchEvent(new Event('submit',{cancelable:true,bubbles:true}))");
    await waitFor(() => messages.filter(message => message.command === "generate").length > mapGenerateCount, "procedural regenerate action");
    assert.equal(messages.at(-1).options.seed, 818);
    assert.equal(await evaluate("document.getElementById('pending-sample').textContent"), "Generating seed 818; the map below is the previous sample.", "an old map is identified while a new seed is pending");
    await screenshot("procedural-map-populated");
    await load(proceduralPreviewHtml(panel.webview, mapOptions, undefined, "LÖVE unavailable"), "Procedural Map Preview");
    assert.equal(await evaluate("document.querySelector('.status:not([hidden])').textContent"), "LÖVE unavailable");
    const audioReloadCount = messages.filter(message => message.command === "reload").length;
    await load(audioExplorerErrorHtml(panel.webview, new Error("Server unavailable")), "Audio Workbench");
    assert.equal(await evaluate("document.querySelector('[role=alert]').textContent"), "Server unavailable");
    await evaluate("document.getElementById('reload').click()");
    await waitFor(() => messages.filter(message => message.command === "reload").length > audioReloadCount, "audio retry action");
    const profileBuild = path.resolve("profile-fixture");
    const sourceMap = { generated: path.join(profileBuild, "main.lua"), sourcePath: path.join(profileBuild, "main.tua"),
      lineMappings: [{ generatedLine: 9, sourceLine: 4 }] };
    const sampledStack = `@${sourceMap.generated}:9\n[C]:0`;
    const profile = buildProfileModel({
      reason: "duration", durationMs: 100, frameCount: 0, sampleCount: 7, frames: [],
      stacks: [{ stack: sampledStack, count: 6 }, { stack: "<native>", count: 1 }],
      sampleEvents: [
        { stackId: 1, atMs: 10, count: 2 },
        { stackId: 1, atMs: 60, count: 4 },
        { stackId: 2, atMs: 90, count: 1 },
      ],
    }, [sourceMap], profileBuild);
    await load(renderProfileHtml(profile, "test-profile"), "Tua performance capture");
    await evaluate(`(() => {
      const first = document.querySelector('.heat-cell');
      first.focus();
      first.dispatchEvent(new KeyboardEvent('keydown', {key: 'ArrowRight', bubbles: true}));
    })()`);
    assert.equal(await evaluate("document.activeElement.dataset.timeSamples"), "0.050 s – 0.075 s · 4 samples");
    assert.equal(await evaluate("document.activeElement.tabIndex"), 0);
    assert.equal(await evaluate("document.querySelector('.heat-cell').tabIndex"), -1);
    await evaluate("document.activeElement.click()");
    assert.equal(await evaluate("document.querySelector('#heat-selection').textContent"), "0.050 s – 0.075 s · 4 samples");
    assert.equal(await evaluate("document.querySelector('#heat-stack').textContent"), sampledStack);
    assert.equal(await evaluate("document.activeElement.getAttribute('aria-pressed')"), "true");
    assert.equal(await evaluate(`(() => {
      const tick = document.querySelector('.heat-ticks span:nth-child(3)').getBoundingClientRect();
      return Math.abs(tick.left + tick.width / 2 - document.activeElement.getBoundingClientRect().left) < 1;
    })()`), true, "time labels align with bin boundaries");
    assert.equal(await evaluate("document.querySelector('#heat-source').hidden"), false);
    await screenshot("profiler-stack-heatmap");
    await evaluate("document.querySelector('#heat-source').click()");
    await waitFor(() => messages.some(message => message.type === "timelineSource" && message.index === 0), "heatmap source navigation");
    await evaluate("document.querySelector('.heat-row:last-child .heat-cell').click()");
    assert.equal(await evaluate("document.querySelector('#heat-stack').textContent"), "<native>");
    assert.equal(await evaluate("document.querySelector('#heat-source').hidden"), true);
    for (const [theme, className] of [["Light Modern", "vscode-light"], ["Default High Contrast", "vscode-high-contrast"], ["Default High Contrast Light", "vscode-high-contrast-light"]]) {
      await vscode.workspace.getConfiguration("workbench").update("colorTheme", theme, vscode.ConfigurationTarget.Global);
      await waitFor(() => evaluate(`document.body.classList.contains(${JSON.stringify(className)})`), theme + " theme");
      await screenshot(className);
    }
    const { propertiesHtml } = require("../../src/inspector/layout-properties");
    await load(propertiesHtml(vscode, panel.webview, propertiesDir), "Layout Properties");
    const axis = { mode: "fixed", assigned: 144, required: 160, requested: 144, available: 300, shortfall: 16, limit: "fixed" };
    const box = { width: 144, height: 44, x: 4, y: 9 };
    await panel.webview.postMessage({
      key: "selection", names: ["desk", "book"], kind: "box", source: "board.tua:4",
      detail: { target: box, inner: box, width: axis, height: { ...axis, assigned: 44, shortfall: 0 },
        top: 0, right: 0, bottom: 0, left: 0, editable: true },
    });
    await waitFor(() => evaluate("document.querySelector('#name').textContent === 'book'"), "layout selection");
    assert.equal(await evaluate("document.querySelector('#warning').textContent"), "Width short by 16 px");
    await evaluate(`document.querySelector('input[aria-label="Width"]').dispatchEvent(new KeyboardEvent('keydown', {key: "ArrowUp", shiftKey: true}))`);
    await waitFor(() => messages.some(m => m.key === "selection" && m.field === "width" && m.value === 154), "width scrub");
    await evaluate("document.querySelector('[aria-controls=computed]').click()");
    assert.equal(await evaluate("document.querySelector('#computed').hidden"), false);
    await evaluate("document.querySelector('#top').click()");
    assert.equal(await evaluate("document.activeElement.getAttribute('aria-label')"), "Top padding");
    await panel.webview.postMessage({ status: "offline" });
    await waitFor(() => evaluate("document.querySelector('main').hidden"), "disconnect clears controls");
    assert.deepEqual(browser.errors, [], "preview scripts must not throw");
    console.log("Preview webviews passed: animation, graphs, localization, profiler heatmap, error recovery, focus, and selection persistence.");
  } finally {
    workbench.dispose();
    browser.dispose();
    panel.dispose();
  }
}

module.exports = { run };
