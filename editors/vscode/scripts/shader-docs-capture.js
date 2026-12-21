"use strict";

// Populate the documentation gallery using the real VS Code custom editor
// and stock LÖVE. Capture in a disposable project and profile.
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const net = require("node:net");
const assert = require("node:assert/strict");
const { spawnSync, execFileSync } = require("node:child_process");
const { hash } = require("./readme-screenshot-artifacts");
const extension = path.resolve(__dirname, "..");
const repository = path.resolve(extension, "../..");
const assets = path.join(repository, "examples/features/src/assets");
const output = path.resolve(process.env.TUA_SHADER_DOCS_OUTPUT || path.join(repository, "docs/assets/shader-graph"));
const examples = ["wave", "astronaut", "eclipse", "screen-print", "color-tiles", "billboard", "color-layers"];
const screenshots = ["graph-wave", "graph-preview"];
const details = [
  "graph-palette", "graph-node-card", "graph-node-example", "graph-connect",
  "graph-presets", "graph-controls", "graph-stage-review", "graph-stage-wire",
  "graph-draft", "graph-find",
];
const imageNames = [...screenshots, ...details, ...examples];
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));

exports.run = async () => {
  const vscode = require("vscode");
  const { BrowserSession, waitFor } = require("../test/webview/cdp");
  const { graphViews } = require("../test/real-server/suite/shader-graph");
  const root = vscode.workspace.workspaceFolders[0].uri.fsPath;
  const command = (name, ...args) => vscode.commands.executeCommand(name, ...args);
  await vscode.extensions.getExtension("SolenodonteLabs.tua").activate();
  const targets = await (await fetch("http://127.0.0.1:" + process.env.TUA_REAL_SERVER_CDP_PORT + "/json/list")).json();
  const browser = await BrowserSession.connect(targets.find(t => t.type === "page" && t.url.includes("workbench")).webSocketDebuggerUrl);
  let view;
  try {
    await browser.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 960, deviceScaleFactor: 1, mobile: false });
    await command("workbench.action.closeAllEditors");
    await command("workbench.action.closeSidebar");
    await command("workbench.action.closeAuxiliaryBar");
    await command("workbench.action.closePanel");
    const openGraph = async (name, label) => {
      view?.browser.dispose();
      await command("workbench.action.closeAllEditors");
      // Chromium may retain a closing iframe briefly. Wait until its target
      // disappears so the next graph is read from the new document.
      await waitFor(async () => {
        const list = await (await fetch("http://127.0.0.1:" + process.env.TUA_REAL_SERVER_CDP_PORT + "/json/list")).json();
        return !list.some(target => target.type === "iframe" && target.url.startsWith("vscode-webview:"));
      }, "previous graph to close", 15000);
      const uri = vscode.Uri.file(path.join(root, "src/assets", name + ".glsl"));
      await command("vscode.openWith", uri, "tua.shaderGraph", vscode.ViewColumn.One);
      [view] = await graphViews(label);
      await browser.send("Page.bringToFront");
      await browser.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      await view.browser.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      return vscode.workspace.openTextDocument(uri);
    };
    const wave = await openGraph("wave", "sin(uv.y * 20.0 + time)");
    const run = code => view.evaluate("(() => {" + code + "})()");
    const click = selector => run("document.querySelector(" + JSON.stringify(selector) + ").click()");
    const has = selector => run("return !!document.querySelector(" + JSON.stringify(selector) + ")");
    const input = (selector, value) => run(`
      const field = document.querySelector(${JSON.stringify(selector)});
      field.value = ${JSON.stringify(value)};
      field.dispatchEvent(new Event("input", { bubbles: true }));
    `);
    const capture = async (name, selector, padding = 10) => {
      await command("notifications.clearAll");
      await browser.send("Page.bringToFront");
      await browser.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 20, y: 20 });
      await sleep(500);
      // Crop the actual rendered UI for a readable documentation close-up.
      // Use the same visible webview origin as the editor interaction tests.
      const options = { format: "png" };
      if (selector) {
        const origin = await browser.evaluate(`(() => {
          const frame = [...document.querySelectorAll("iframe")].find(f => f.src.startsWith("vscode-webview:") && f.clientWidth);
          const { x, y } = frame.getBoundingClientRect();
          return { x, y };
        })()`);
        const rect = await run(`const boxes = [...document.querySelectorAll(${JSON.stringify(selector)})].map(el => el.getBoundingClientRect());
          const x = Math.min(...boxes.map(box => box.left));
          const y = Math.min(...boxes.map(box => box.top));
          return { x, y, width: Math.max(...boxes.map(box => box.right)) - x,
            height: Math.max(...boxes.map(box => box.bottom)) - y };`);
        const x = Math.max(0, Math.floor(origin.x + rect.x - padding));
        const y = Math.max(0, Math.floor(origin.y + rect.y - padding));
        const right = Math.min(1440, Math.ceil(origin.x + rect.x + rect.width + padding));
        const bottom = Math.min(960, Math.ceil(origin.y + rect.y + rect.height + padding));
        assert(right > x && bottom > y, name + " must be visible");
        options.clip = { x, y, width: right - x, height: bottom - y, scale: 1 };
      }
      const shot = await browser.send("Page.captureScreenshot", options);
      fs.writeFileSync(path.join(process.env.TUA_SHADER_CAPTURE_TEMP, name + ".png"), Buffer.from(shot.data, "base64"));
      console.log("Captured " + name);
    };
    try {
      await waitFor(() => run('return document.querySelector(\'[data-preview-final="true"]\')?.dataset.state === "ready"'), "wave output preview", 30000);
    } catch (error) {
      console.error(await run('return document.querySelector(\'[data-preview-final="true"]\')?.outerHTML.slice(0, 1000)'));
      throw error;
    }
    await click("#fit");
    await capture("graph-wave");
    await click("#preview-tab");
    await click('.node[data-boundary="pixel"] strong');
    await waitFor(() => run('return document.querySelector(".preview-header strong")?.textContent === "Pixel Color"'), "selected Pixel Color");
    await waitFor(() => run('return document.querySelector(".preview-status")?.dataset.state === "ready"'), "preview panel", 30000);
    await run(`const sprite = document.querySelector('[aria-label="Sprite"]');
      sprite.value = "custom"; sprite.dispatchEvent(new Event("change"));`);
    const player = await waitFor(() => run(`return [...document.querySelector('[aria-label="Sprite image"]').options].find(o => o.value.endsWith("player.png"))?.value`), "project sprite");
    await run(`const picker = document.querySelector('[aria-label="Sprite image"]');
      picker.value = ${JSON.stringify(player)}; picker.dispatchEvent(new Event("change"));`);
    await waitFor(() => run(`const canvas = document.querySelector(".preview-canvas");
      if (document.querySelector(".preview-status")?.dataset.state !== "ready") return false;
      const rgba = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
      const stage = canvas.closest(".preview-stage").getBoundingClientRect();
      return stage.height >= 180 && rgba.some((value, i) => i % 4 === 0 && Math.abs(value - rgba[i + 1]) > 20);`), "colored project sprite", 30000);
    await click("#fit");
    await capture("graph-preview");
    await click("#details");
    // Show one authored calculation at its natural editing zoom.
    await click('.node[data-builtin="Sine"] strong');
    await click("#focus-selection");
    await waitFor(() => run('return document.getElementById("zoom-reset").textContent === "100%"'), "focused Sine at editing zoom");
    await capture("graph-node-card", '.node[data-builtin="Sine"]', 36);
    // The real palette and offline node example, including typed ports.
    await click("#show-palette");
    await input("#search-nodes", "noise");
    await waitFor(() => run('return document.querySelectorAll("#palette-items [data-item]").length >= 3'), "noise palette results");
    await capture("graph-palette", "#palette .palette-top, #palette .palette-search, #palette .palette-filters, #palette-items details");
    await input("#search-nodes", "sine");
    await waitFor(() => has('[aria-label="View Sine example"]'), "Sine example action");
    await click('[aria-label="View Sine example"]');
    await waitFor(() => has("#node-example[open]"), "typed Sine example");
    await capture("graph-node-example", "#node-example");
    await click("#node-example button");
    await waitFor(async () => !await has("#node-example"), "close example");
    // Place a draft without changing the shader and show its editable input.
    await waitFor(() => has('[aria-label="Add Sine at center"]'), "place Sine draft action");
    await click('[aria-label="Add Sine at center"]');
    await waitFor(() => has('.node.draft[data-label="Sine"]'), "unconnected Sine draft");
    await click("#close-palette");
    await click('.node.draft[data-label="Sine"] strong');
    await click("#focus-selection");
    await capture("graph-draft", '.node.draft[data-label="Sine"]', 24);
    assert.equal(wave.getText(), fs.readFileSync(path.join(assets, "wave.glsl"), "utf8"));
    await click('.node.draft[data-label="Sine"] [aria-label="Discard draft"]');
    await waitFor(async () => !await has(".node.draft"), "discard demonstration draft");
    // Show the real source-derived find results.
    await click("#find-nodes");
    await input("#find-query", "multiply");
    await waitFor(() => run('return document.getElementById("find-results").innerText.includes("Multiply")'), "find Multiply calculations");
    await capture("graph-find", "#graph-find");
    await click("#find-close");
    // Clicking an authored output shows only eligible connection choices.
    await click('.node[data-label="20.0"] strong');
    await click("#focus-selection");
    await click('.node[data-label="20.0"] .source');
    await waitFor(() => has("#wire-menu[open]"), "open typed connection picker");
    await input("#wire-menu input", "multiply");
    await waitFor(() => run('return document.querySelector("#wire-menu section")?.innerText.includes("Multiply")'), "compatible multiply sockets");
    await capture("graph-connect", "#wire-menu");
    await run('Array.from(document.querySelectorAll("#wire-menu button")).find(button => button.textContent === "Cancel").click()');
    await click("#fit");
    await waitFor(() => run('return !document.getElementById("show-presets").disabled'), "presets available");
    await click("#show-presets");
    await input("#preset-search", "wave");
    await waitFor(() => run('return document.getElementById("preset-source").textContent.includes("tuaPresetWave")'), "Wave template preview");
    await capture("graph-presets", "#presets");
    await click("#preset-cancel");
    assert.equal(wave.getText(), fs.readFileSync(path.join(assets, "wave.glsl"), "utf8"));

    // Use the existing two-image sample for runtime and local controls.
    const controls = await openGraph("controls", "0.125");
    await click("#details");
    await click("#controls-tab");
    await waitFor(() => has('[data-parameter="tint"]'), "color controls");
    // Expand the controls for the literal bindings without unrelated textures
    // pushing the tint below the visible panel.
    await input("#controls-body input[type=search]", "local defaults");
    await waitFor(() => has('[data-parameter="tint"]') && has('[data-parameter="offset"]'), "local defaults");
    await capture("graph-controls", "#inspector");
    assert.equal(controls.getText(), fs.readFileSync(path.join(assets, "controls.glsl"), "utf8"));

    // Author a real stage connection through the visible review dialog.
    const stage = await openGraph("stage-link", "vec2 band = uv;");
    const original = stage.getText();
    await click("#details");
    await click("#controls-tab");
    await waitFor(() => has("[data-pass-value]"), "pass vertex value");
    await click("[data-pass-value]");
    await waitFor(() => has("#parameter-dialog[open]"), "stage connection picker");
    await run('document.querySelector("#parameter-dialog input").value = "meshUV"');
    await click("#parameter-dialog button.primary");
    await waitFor(() => has("#parameter-dialog pre"), "preview stage connection");
    assert.deepEqual(await run('return [...document.querySelectorAll("#parameter-dialog pre")].map(el => el.textContent)'),
      ["varying vec2 meshUV;", "meshUV = gradient;", "uv → meshUV"]);
    await capture("graph-stage-review", "#parameter-dialog");
    assert.equal(stage.getText(), original);
    await click("#parameter-dialog button.primary");
    await waitFor(() => has(".react-flow__edge.stage-wire"), "render interpolated stage wire");
    assert.match(stage.getText(), /varying vec2 meshUV;/);
    assert.match(stage.getText(), /meshUV = gradient;/);
    assert.match(stage.getText(), /vec2 band = meshUV;/);
    await click("#close-inspector");
    await click("#fit");
    if (await has('#toast[data-open="true"] #toast-close:not([hidden])')) await click("#toast-close");
    await capture("graph-stage-wire", ".stage-region", 16);
    // Restore the disposable shader before closing it.
    const restore = new vscode.WorkspaceEdit();
    restore.replace(stage.uri, new vscode.Range(stage.positionAt(0), stage.positionAt(stage.getText().length)), original);
    assert(await vscode.workspace.applyEdit(restore));
    await stage.save();
  } finally {
    view?.browser.dispose();
    browser.dispose();
    await command("workbench.action.closeAllEditors");
  }
};

function inspect(directory) {
  return imageNames.map(name => {
    const file = name + ".png";
    const bytes = fs.readFileSync(path.join(directory, file));
    assert(bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])), file + " is not PNG");
    const width = bytes.readUInt32BE(16);
    const height = bytes.readUInt32BE(20);
    if (details.includes(name)) {
      assert(width >= 140 && width <= 1440, file + " crop width");
      assert(height >= 90 && height <= 960, file + " crop height");
    } else {
      assert.equal(width, screenshots.includes(name) ? 1440 : 384, file + " width");
      assert.equal(height, screenshots.includes(name) ? 960 : 384, file + " height");
    }
    return { file, width, height, sha256: hash(bytes) };
  });
}

function verify() {
  const manifest = JSON.parse(fs.readFileSync(path.join(output, "capture.json"), "utf8"));
  assert.equal(manifest.schemaVersion, 1);
  assert.deepEqual(inspect(output), manifest.images);
  console.log("Verified " + manifest.images.length + " Shader Graph documentation images");
}

async function main() {
  if (process.argv.includes("--check")) return verify();
  const executable = require("../test/vscode-executable").localVSCodeExecutable();
  if (!executable) throw new Error("Set VSCODE_EXECUTABLE_PATH to a graphical VS Code installation.");
  const compiler = path.resolve(process.env.TUA_REAL_SERVER_PATH || path.join(extension, "bin", process.platform === "win32" ? "tua.exe" : "tua"));
  const compilerVersion = execFileSync(compiler, ["--version"], { encoding: "utf8" }).trim();
  const love = process.env.TUA_LOVE_BIN || "love";
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), "tua-shader-docs-"));
  const captures = path.join(temp, "captures");
  try {
    fs.mkdirSync(captures);
    const project = path.join(temp, "Shader Graph");
    const source = path.join(project, "src/assets");
    fs.mkdirSync(source, { recursive: true });
    for (const name of [...examples.map(name => name + ".glsl"), "controls.glsl", "stage-link.glsl", "player.png", "detail.png"]) {
      fs.copyFileSync(path.join(assets, name), path.join(source, name));
    }
    fs.writeFileSync(path.join(project, "tua.toml"), 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n');
    fs.writeFileSync(path.join(project, "src/main.tua"), 'local wave = shader "assets/wave.glsl"\nwave:send("time", 1.5)\n');
    const game = path.join(temp, "render");
    fs.mkdirSync(game);
    fs.cpSync(source, path.join(game, "assets"), { recursive: true });
    fs.copyFileSync(path.join(__dirname, "shader-docs-render.lua"), path.join(game, "main.lua"));
    const rendered = spawnSync(love, [game], {
      env: { ...process.env, TUA_SHADER_CAPTURE_TEMP: captures }, stdio: "inherit", timeout: 30000,
    });
    if (rendered.error || rendered.status !== 0) throw rendered.error || new Error("Stock LÖVE shader capture failed");
    const user = path.join(temp, "user");
    fs.mkdirSync(path.join(user, "User"), { recursive: true });
    fs.writeFileSync(path.join(user, "User/settings.json"), JSON.stringify({
      "workbench.colorTheme": "Indigo Carbon HC", "workbench.iconTheme": "tua-icons",
      "workbench.startupEditor": "none", "telemetry.telemetryLevel": "off",
      "tua.server.path": compiler, "editor.minimap.enabled": false,
    }));
    const server = net.createServer();
    await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
    const port = server.address().port;
    await new Promise(resolve => server.close(resolve));
    await require("@vscode/test-electron").runTests({
      extensionDevelopmentPath: [extension, path.join(extension, "themes")],
      extensionTestsPath: __filename,
      vscodeExecutablePath: executable,
      extensionTestsEnv: { TUA_REAL_SERVER_CDP_PORT: String(port), TUA_SHADER_CAPTURE_TEMP: captures, TUA_SERVER_PATH: compiler },
      launchArgs: [project, "--disable-workspace-trust", "--skip-welcome", "--skip-release-notes",
        "--disable-extension=github.copilot-chat", "--disable-extension=github.copilot",
        "--user-data-dir=" + user, "--extensions-dir=" + path.join(temp, "extensions"), "--remote-debugging-port=" + port],
    });
    const images = inspect(captures);
    const manifest = {
      schemaVersion: 1, capturedAt: new Date().toISOString(), compilerVersion,
      extensionVersion: require("../package.json").version,
      loveVersion: execFileSync(love, ["--version"], { encoding: "utf8" }).trim(),
      bundleSha256: hash(fs.readFileSync(path.join(extension, "dist/extension.js"))),
      images,
    };
    fs.mkdirSync(output, { recursive: true });
    for (const { file } of images) fs.copyFileSync(path.join(captures, file), path.join(output, file));
    fs.writeFileSync(path.join(output, "capture.json"), JSON.stringify(manifest, null, 2) + "\n");
    verify();
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
}

if (require.main === module) main().catch(error => { console.error(error); process.exitCode = 1; });
