"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueCastAuthoring(mainPath) {
  const folder = path.dirname(mainPath);
  const castPath = path.join(folder, "a_library_cast.tua");
  const sourcePath = path.join(folder, "cast-authoring.tdialogue");
  fs.writeFileSync(castPath, 'return { Captain = { name = "Captain", color = "#d3a96e" } }\n');
  fs.writeFileSync(path.join(folder, "a_library_existing.tua"), 'return { Guide = { name = "Mara" } }\n');
  fs.writeFileSync(path.join(folder, "a_library_forward.tua"), 'return require("a_library_cast")\n');
  fs.writeFileSync(path.join(folder, "a_library_bad.tua"), 'return { Wrong = { name = 4 } }\n');
  fs.writeFileSync(sourcePath, '@dialogue 1\n@characters Existing "a_library_existing"\n[start]\n// @id welcome\n: Welcome. (end)\n[unused]\n// @id bye\n: Bye. (end)\n');
  const document = await vscode.workspace.openTextDocument(sourcePath);
  await vscode.workspace.getConfiguration("tua").update("preview.enabled", true, vscode.ConfigurationTarget.Workspace);
  await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
  await waitFor(() => vscode.languages.getDiagnostics(document.uri).some(diagnostic => diagnostic.message.includes("unreachable")), "initial dialogue diagnostics");
  await vscode.commands.executeCommand("tua.previewDialogue");
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const webview = await previewContext(port, "Dialogue Preview");
  let context = webview.context;
  const evaluate = expression => webview.browser.evaluate(expression, context);
  const click = selector => evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
  const set = (selector, value) => evaluate(`(() => {
    const input = document.querySelector(${JSON.stringify(selector)});
    input.value = ${JSON.stringify(value)};
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
  const wait = (predicate, label) => waitFor(async () => {
    try {
      context = await webview.browser.documentContext("Dialogue Preview");
      return await evaluate(predicate);
    } catch { return false; }
  }, label, 15000);
  async function ready() {
    await wait(`(() => {
      const flow = document.getElementById("flow-pane");
      if (flow?.hidden) document.getElementById("expand-dialogue")?.click();
      return document.querySelector(".workspace-header")?.dataset.documentVersion === ${JSON.stringify(String(document.version))} &&
        !!document.querySelector(".dialogue-node");
    })()`, "current dialogue preview").catch(async error => {
      const state = await evaluate(`({ version: document.querySelector(".workspace-header")?.dataset.documentVersion,
        nodes: document.querySelectorAll(".dialogue-node").length, message: document.body.innerText.slice(0, 800) })`);
      throw new Error(`${error.message}: expected ${document.version}, ${JSON.stringify(state)}`);
    });
    await evaluate('if (document.getElementById("dialogue-panel").hidden) document.getElementById("graph-toggle-tools").click()');
  }
  async function apply(selector, expected) {
    let requested = false;
    await waitFor(async () => {
      try {
        context = await webview.browser.documentContext("Dialogue Preview");
        if (await evaluate('!document.getElementById("graph-proposal").hidden')) return true;
        const clicked = await evaluate(`(() => {
          const button = document.querySelector(${JSON.stringify(selector)});
          const status = document.getElementById("graph-edit-status").textContent;
          if (!button || button.disabled || button.closest("[hidden], [inert]") || (${requested} && status)) return false;
          button.click();
          return true;
        })()`);
        if (clicked) requested = true;
        return false;
      } catch { return false; }
    }, "validated source proposal", 15000).catch(async error => {
      throw new Error(error.message + ": " + await evaluate('document.getElementById("graph-edit-status").textContent'));
    });
    await click("#graph-apply");
    await waitFor(() => expected.test(document.getText()), "source applied");
    await ready();
  }
  async function capture(name) {
    if (!process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) return;
    fs.mkdirSync(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, { recursive: true });
    const all = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = await BrowserSession.connect(all.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      await vscode.commands.executeCommand("notifications.clearAll");
      const shot = await page.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, name), Buffer.from(shot.data, "base64"));
    } finally { page.dispose(); }
  }
  try {
    await ready();
    await click('[data-graph-tab="write"]');
    await click("#writing-characters");
    await click("#cast-browse");
    const cast = '[data-cast-module="a_library_cast"]';
    const existing = '[data-cast-module="a_library_existing"]';
    const forward = '[data-cast-module="a_library_forward"]';
    await wait(`document.querySelector(${JSON.stringify(cast)})?.textContent.includes("Captain") && document.querySelector(${JSON.stringify(existing)})?.textContent.includes("Imported as Existing")`, "typed cast library");
    assert.equal(await evaluate('!!document.querySelector(\'[data-cast-module="a_library_bad"]\')'), false);
    await click(existing);
    assert(await evaluate('document.getElementById("graph-edit-status").textContent.includes("Already available")'));

    const showcasePortraits = path.resolve(__dirname, "../../../../../examples/dialogue/showcase/src/assets/portraits");
    fs.copyFileSync(path.join(showcasePortraits, "mara.png"), path.join(folder, "ada.png"));
    fs.copyFileSync(path.join(showcasePortraits, "mara.happy.png"), path.join(folder, "ada-happy.png"));
    const shared = await vscode.workspace.openTextDocument(castPath);
    const update = new vscode.WorkspaceEdit();
    update.replace(shared.uri, new vscode.Range(0, 0, shared.lineCount, 0), `return {
  Pilot = {
    name = "Ada",
    color = "#6eaebc",
    portrait = "ada.png",
    expressions = { happy = { portrait = "ada-happy.png" } },
    speech = Dialogue.speechProfile({
      sampleSet = "pilot", pitchMin = 0.9, pitchMax = 1.1,
      variation = 0.2, gain = 0.4, minCueInterval = 0.05, cadence = "character",
    }),
  },
}
`);
    assert(await vscode.workspace.applyEdit(update));
    await wait(`document.querySelector(${JSON.stringify(cast)})?.textContent.includes("Ada") && document.querySelector(${JSON.stringify(forward)})?.textContent.includes("Ada")`, "unsaved cast and re-export refresh");
    await set("#cast-search", "Ada");
    assert(await evaluate(`!!document.querySelector(${JSON.stringify(cast)}) && !document.querySelector(${JSON.stringify(existing)})`));
    await set("#cast-search", "");
    await click(cast);
    await set("#cast-import-alias", "Crew");
    await evaluate('document.getElementById("cast-import-form").scrollIntoView({ block: "center" })');
    await capture("dialogue-cast-library.png");
    await apply("#cast-import-review", /@characters Crew "a_library_cast"/);

    await click('[data-graph-tab="character"]');
    await click("#cast-local-new");
    await set("#cast-local-id", "Herald");
    await set("#cast-local-name", "The Herald");
    await apply("#cast-local-review", /@character Herald "The Herald"/);
    await click('[data-graph-tab="write"]');
    await wait('["Crew.Pilot", "Existing.Guide", "Herald"].every(id => [...document.getElementById("writing-speaker").options].some(option => option.value === id))', "imported and local speaker options");
    await click("#writing-new-line");
    await set("#writing-speaker", "Crew.Pilot");
    await set("#writing-text", "We are ready.");
    await click("#writing-new-presentation summary");
    await wait(`!!document.querySelector(${JSON.stringify('#writing-new-presentation select[aria-label="Character expression"] option[value=happy]')})`, "checked expression picker");
    await set('#writing-new-presentation select[aria-label="Character expression"]', "happy");
    await wait('document.querySelector("#writing-new-presentation .writing-character-card img")?.naturalWidth > 0 && !document.querySelector("#writing-new-presentation .writing-character-card img").hidden', "selected expression portrait");
    await set('#writing-new-presentation select[aria-label="Character chatter"]', "character");
    await evaluate('document.querySelector("#writing-new-presentation").scrollIntoView({ block: "center" })');
    await capture("dialogue-presentation-composer.png");
    await apply("#writing-insert", /Crew.Pilot: We are ready\.\n@expression happy\n@speech character/);
    await wait('document.querySelector(".node-excerpt")?.textContent.includes("Ada")', "imported character in rendered graph");
    assert(shared.isDirty);
    assert(fs.readFileSync(castPath, "utf8").includes("Captain"));
    await capture("dialogue-cast-utterance.png");
    await click('[data-graph-tab="write"]');
    await click(".writing-line-summary");
    await set(".writing-line-heading select", "Existing.Guide");
    await wait('document.querySelector(".writing-line .writing-presentation-issue")?.textContent.includes("declared by this speaker")', "speaker dependency conflict");
    assert.equal(await evaluate('document.querySelector(".writing-line .writing-save").disabled'), true);
    await set('.writing-line select[aria-label="Character expression"]', "");
    await set('.writing-line select[aria-label="Character chatter"]', "off");
    await wait('!document.querySelector(".writing-line .writing-save").disabled', "speaker conflict resolved");
    await apply(".writing-line .writing-save", /Existing.Guide: We are ready\.\n@speech off/);
    assert(!document.getText().includes("@expression happy"));
  } finally {
    webview.browser.dispose();
  }
  console.log("REAL_SERVER_DIALOGUE_CAST_AUTHORING cast discovery, local speakers, portrait selection, chatter and speaker conflict edits passed");
}

module.exports = { verifyDialogueCastAuthoring };
