"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueVoiceAuthoring(mainPath) {
  const document = await vscode.workspace.openTextDocument(path.join(path.dirname(mainPath), "scene.tdialogue"));
  await vscode.workspace.getConfiguration("tua").update("preview.enabled", true, vscode.ConfigurationTarget.Workspace);
  await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("tua.previewDialogue");
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const webview = await previewContext(port, "Dialogue Preview");
  let context = webview.context;
  const evaluate = expression => webview.browser.evaluate(expression, context);
  const click = selector => evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
  const set = (selector, value) => evaluate(`(() => {
    const input = document.querySelector(${JSON.stringify(selector)});
    if (input.type === "checkbox") input.checked = ${JSON.stringify(value)};
    else input.value = ${JSON.stringify(value)};
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
  const wait = (predicate, label) => waitFor(async () => {
    try {
      context = await webview.browser.documentContext("Dialogue Preview");
      return await evaluate(predicate);
    } catch { return false; }
  }, label, 20000);
  async function ready() {
    await wait(`document.querySelector(".workspace-header")?.dataset.documentVersion === ${JSON.stringify(String(document.version))} &&
      !!document.querySelector(".dialogue-node")`, "current dialogue preview");
    await evaluate('if (document.getElementById("dialogue-panel").hidden) document.getElementById("graph-toggle-tools").click()');
    await set("#section-picker", "1");
    await click('[data-graph-tab="write"]');
  }
  async function apply(selector, expected) {
    await click(selector);
    await wait('!document.getElementById("graph-proposal").hidden', "voice edit source proposal").catch(async error => {
      throw new Error(error.message + ": " + await evaluate('document.getElementById("graph-edit-status").textContent'));
    });
    await click("#graph-apply");
    await waitFor(() => expected(document.getText()), "voice source applied");
    await ready();
  }
  async function capture(name) {
    const directory = process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS;
    if (!directory) return;
    fs.mkdirSync(directory, { recursive: true });
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = await BrowserSession.connect(targets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      await vscode.commands.executeCommand("notifications.clearAll");
      const shot = await page.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(directory, name), Buffer.from(shot.data, "base64"));
    } finally { page.dispose(); }
  }
  try {
    await ready();
    await click("#writing-new-line");
    await set("#writing-text", "An additional recording.");
    const composer = "#writing-new-presentation .writing-voice";
    await click(composer + " summary");
    await wait(`!!document.querySelector(${JSON.stringify(composer + ' datalist option[value="harbor.greeting"]')})`, "authored cue suggestion");
    await click(composer + ' button[aria-label="Find authored and typed audio cues"]');
    await wait(`!!document.querySelector(${JSON.stringify(composer + ' datalist option[value="typed_greeting"]')})`, "checked audio-system cue suggestion");
    await wait(`!!document.querySelector(${JSON.stringify(composer + ' .writing-cue-options button[aria-label="Select cue typed_greeting"]')})`, "visible project cue results");
    await evaluate(`document.querySelector(${JSON.stringify(composer + " .writing-cue-results")}).scrollIntoView({ block: "center" })`);
    await capture("dialogue-voice-cues.png");
    await click(composer + ' .writing-cue-options button[aria-label="Select cue typed_greeting"]');
    assert.equal(await evaluate(`document.querySelector(${JSON.stringify(composer + " .writing-cue-results")}).hidden`), true, "cue selection closes the results list");
    await wait(`document.querySelector(${JSON.stringify(composer + ' select[aria-label="Associated recording"]')})?.textContent.includes("Audio system")`, "typed cue asset mapping");
    await click(composer + ' button[aria-label="Load the selected recording for playback"]');
    await wait(`document.querySelector(${JSON.stringify(composer + " audio")})?.readyState >= 1 &&
      document.querySelector(${JSON.stringify(composer + " audio")}).duration > 0 &&
      !document.querySelector(${JSON.stringify(composer + " .writing-audio-play")}).disabled`, "typed cue audio audition");
    const duration = await evaluate(`document.querySelector(${JSON.stringify(composer + " audio")}).duration`);
    await set(composer + ' input[aria-label="Voice recording position"]', duration / 2);
    await wait(`Math.abs(document.querySelector(${JSON.stringify(composer + " audio")}).currentTime - ${duration / 2}) < 0.025`, "audio transport seeking");
    await set(composer + ' input[aria-label="Voice recording volume"]', 0.4);
    assert.equal(await evaluate(`document.querySelector(${JSON.stringify(composer + " audio")}).volume`), 0.4);
    await webview.browser.send("Runtime.evaluate", {
      expression: `document.querySelector(${JSON.stringify(composer + " .writing-audio-play")}).click()`,
      contextId: context, userGesture: true, returnByValue: true,
    });
    await wait(`!document.querySelector(${JSON.stringify(composer + " audio")}).paused ||
      document.querySelector(${JSON.stringify(composer + " audio")}).ended`, "explicit play action");
    await set(composer + ' input[aria-label="Voice cue"]', "harbor.greeting");
    assert.equal(await evaluate(`document.querySelector(${JSON.stringify(composer + " audio")}).hidden`), true, "changing cues clears the previous audio");
    await set(composer + ' input[aria-label="Source recording locale"]', "fr");
    await set(composer + ' select[aria-label="Voice fallback"]', "source");
    await set(composer + ' input[aria-label="Mix recorded voice with chatter"]', true);
    await wait(`document.querySelector(${JSON.stringify(composer + ' .writing-recording-fields')})?.textContent.includes("src/guide.wav")`, "existing associated recording");
    await click(composer + ' button[aria-label="Load the selected recording for playback"]');
    await wait(`document.querySelector(${JSON.stringify(composer + " audio")})?.readyState >= 1`, "local audio audition");
    assert.equal(await evaluate(`document.querySelector(${JSON.stringify(composer + " audio")}).paused`), true, "audio does not autoplay");
    const mix = composer + ' input[aria-label="Mix recorded voice with chatter"]';
    await set(mix, false);
    assert.equal(await evaluate(`document.querySelector(${JSON.stringify(composer + " audio")}).hidden`), false, "changing chatter keeps the recording loaded");
    await set(mix, true);
    await evaluate(`document.querySelector(${JSON.stringify(composer)}).scrollIntoView({ block: "center" })`);
    await capture("dialogue-voice-composer.png");
    assert.equal(await evaluate(`(() => {
      const panel = document.getElementById("dialogue-panel");
      const form = document.querySelector(${JSON.stringify(composer)});
      const width = panel.style.width;
      panel.style.width = "275px";
      const fits = form.scrollWidth <= form.clientWidth + 1;
      panel.style.width = width;
      return fits;
    })()`), true, "recording inspector fits a narrow panel");
    await apply("#writing-insert", source => source.includes("An additional recording.") && source.includes('"mixSpeech":true'));
    const newId = document.getText().match(/\/\/ @id ([^\n]+)\n: An additional recording\./)?.[1];
    assert.ok(newId);
    const row = '[data-line-id="' + newId + '"]';
    await click(row + " .writing-line-summary");
    await click(row + " .writing-voice summary");
    await wait(`document.querySelector(${JSON.stringify(row + ' select[aria-label="Associated recording"]')})?.textContent.includes("play.hello")`, "matching recording for saved line");
    await click(row + ' button[aria-label="Reuse this locale recording association on the saved line"]');
    await waitFor(() => {
      const metadata = vscode.workspace.textDocuments.find(item => item.uri.fsPath.endsWith("dialogue-localization.json"));
      return metadata && JSON.parse(metadata.getText()).associations[newId]?.fr?.path === "src/guide.wav";
    }, "recording reused in Localization Explorer metadata");
    await set(row + ' input[aria-label="Voice cue"]', "");
    await apply(row + " .writing-save", source => source.includes(": An additional recording.\n// @id play.hello") &&
      source.includes('@voice {"cue":"harbor.greeting","sourceLocale":"en","fallback":"source"}'));
  } finally {
    webview.browser.dispose();
  }
  console.log("REAL_SERVER_DIALOGUE_VOICE_AUTHORING cue discovery, audition, recording reuse and source edits passed");
}

module.exports = { verifyDialogueVoiceAuthoring };
