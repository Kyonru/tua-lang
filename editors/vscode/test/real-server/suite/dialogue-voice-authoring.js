"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueVoiceAuthoring(mainPath) {
  let document = await vscode.workspace.openTextDocument(path.join(path.dirname(mainPath), "scene.tdialogue"));
  let selectedSection = "1";
  let activeView = "write";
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
    await set("#section-picker", selectedSection);
    await click('[data-graph-tab="' + activeView + '"]');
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
  async function openGroup(label) {
    await evaluate(`Array.from(document.querySelectorAll(".writing-document-disclosure")).find(detail => detail.querySelector("summary strong").textContent === ${JSON.stringify(label)}).open = true`);
  }
  async function verifyDocumentContrast() {
    const ratios = await evaluate(`(() => {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 1;
      const context = canvas.getContext("2d", { willReadFrequently: true });
      function rgba(color) {
        context.clearRect(0, 0, 1, 1);
        context.fillStyle = color;
        context.fillRect(0, 0, 1, 1);
        return Array.from(context.getImageData(0, 0, 1, 1).data).map(value => value / 255);
      }
      function over(foreground, background) {
        return background.map((value, index) => index === 3 ? 1 : foreground[index] * foreground[3] + value * (1 - foreground[3]));
      }
      function luminance(rgb) {
        return rgb.slice(0, 3).map(value => value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4)
          .reduce((total, value, index) => total + value * [0.2126, 0.7152, 0.0722][index], 0);
      }
      return ["#graph-document-tab", "#writing-document-name", "#writing-project-setup", ".writing-document-disclosure > summary strong", ".writing-document-disclosure > summary .meta"].map(selector => {
        const element = document.querySelector(selector);
        const stack = [];
        for (let item = element; item; item = item.parentElement) stack.unshift(rgba(getComputedStyle(item).backgroundColor));
        const background = stack.reduce((base, color) => over(color, base), [1, 1, 1, 1]);
        const fg = luminance(over(rgba(getComputedStyle(element).color), background));
        const bg = luminance(background);
        return { selector, ratio: (Math.max(fg, bg) + 0.05) / (Math.min(fg, bg) + 0.05) };
      });
    })()`);
    for (const { selector, ratio } of ratios) assert(ratio >= 4.5, `${selector} contrast ratio ${ratio.toFixed(2)}:1`);
  }
  try {
    await ready();
    await click("#writing-new-line");
    await set("#writing-text", "An additional recording.");
    await set("#writing-speaker", "Cast.Guide");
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
    const newId = document.getText().match(/\/\/ @id ([^\n]+)\nCast\.Guide: An additional recording\./)?.[1];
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
    await click(row + " .writing-line-summary");
    const delivery = row + " .writing-presentation:not(.writing-voice)";
    await click(delivery + " summary");
    await set(delivery + ' select[aria-label="Character chatter"]', "custom");
    await set(delivery + ' input[aria-label="Chatter sample set"]', "guide.soft");
    await set(delivery + ' input[aria-label="Minimum pitch"]', 0.8);
    await set(delivery + ' input[aria-label="Maximum pitch"]', 1.2);
    await set(delivery + ' input[aria-label="Gain"]', 0.6);
    await set(delivery + ' input[aria-label="Set line timing hints"]', true);
    await set(delivery + ' input[aria-label="Hold (s)"]', 2.5);
    await set(delivery + ' input[aria-label="Fade (s)"]', 0.25);
    await set(delivery + ' input[aria-label="Maximum pitch"]', 0.5);
    assert.equal(await evaluate(`document.querySelector(${JSON.stringify(delivery + ' input[aria-label="Maximum pitch"]')}).getAttribute("aria-invalid")`), "true");
    await set(delivery + ' input[aria-label="Maximum pitch"]', 1.2);
    await set(delivery + ' input[aria-label="Set line timing hints"]', false);
    await set(delivery + ' input[aria-label="Set line timing hints"]', true);
    assert.equal(await evaluate(`document.querySelector(${JSON.stringify(delivery + ' input[aria-label="Hold (s)"]')}).value`), "2.5", "timing toggle retains the in-progress values");
    assert.equal(await evaluate(`(() => {
      const panel = document.getElementById("dialogue-panel");
      const form = document.querySelector(${JSON.stringify(delivery)});
      const width = panel.style.width;
      panel.style.width = "275px";
      const fits = form.scrollWidth <= form.clientWidth + 1;
      panel.style.width = width;
      return fits;
    })()`), true, "timing and chatter inspector fits a narrow panel");
    await evaluate(`document.querySelector(${JSON.stringify(delivery)}).scrollIntoView({ block: "center" })`);
    await capture("dialogue-timing-composer.png");
    await apply(row + " .writing-save", source => source.includes("@timing hold 2.5 fade 0.25") && source.includes('"sampleSet":"guide.soft"'));
    await click(row + " .writing-line-summary");
    await click(delivery + " summary");
    assert.equal(await evaluate(`document.querySelector(${JSON.stringify(delivery + ' input[aria-label="Hold (s)"]')}).value`), "2.5");
    await set(delivery + ' input[aria-label="Set line timing hints"]', false);
    await set(delivery + ' select[aria-label="Character chatter"]', "");
    await apply(row + " .writing-save", source => !source.includes("@timing") && !source.includes("guide.soft"));
    activeView = "document";
    await click("#graph-document-tab");
    await wait('!document.querySelector("#writing-document-settings").hidden', "document header inspector");
    assert.equal(await evaluate('document.querySelector("#graph-write-panel").hidden'), true, "document settings have their own inspector");
    await verifyDocumentContrast();
    await capture("dialogue-document-overview.png");
    if (process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) {
      const config = vscode.workspace.getConfiguration("workbench");
      const theme = config.inspect("colorTheme").workspaceValue;
      const originalTheme = await evaluate('Array.from(document.body.classList).find(name => /^vscode-(light|dark|high-contrast)/.test(name))');
      try {
        await config.update("colorTheme", "Light Modern", vscode.ConfigurationTarget.Workspace);
        await wait('document.body.classList.contains("vscode-light")', "light-theme editor tokens");
        await verifyDocumentContrast();
        await capture("dialogue-document-light.png");
        await config.update("colorTheme", "Default High Contrast", vscode.ConfigurationTarget.Workspace);
        await wait('document.body.classList.contains("vscode-high-contrast")', "high-contrast editor tokens");
        await verifyDocumentContrast();
        await capture("dialogue-document-high-contrast.png");
      } finally {
        await config.update("colorTheme", theme, vscode.ConfigurationTarget.Workspace);
        await wait(`document.body.classList.contains(${JSON.stringify(originalTheme)})`, "restored editor theme");
      }
    }
    await openGroup("Typed modules");
    assert.equal(await evaluate(`(() => {
      const panel = document.getElementById("dialogue-panel");
      const form = document.querySelector("#writing-document-settings");
      const width = panel.style.width;
      panel.style.width = "275px";
      const fits = form.scrollWidth <= form.clientWidth + 1;
      panel.style.width = width;
      return fits;
    })()`), true, "document settings fit a narrow panel");
    await evaluate('document.querySelector("#writing-document-settings").scrollIntoView({ block: "start" })');
    await capture("dialogue-document-settings.png");
    await set('input[aria-label="Context module"]', "story.lua/");
    assert.equal(await evaluate('document.querySelector(\'input[aria-label="Context module"]\').getAttribute("aria-invalid")'), "true");
    assert.equal(await evaluate('document.querySelector(\'button[aria-label="Review Context module"]\').disabled'), true);
    await set('input[aria-label="Context module"]', "missing");
    await evaluate('document.querySelector(\'button[aria-label="Review Context module"]\').focus()');
    await click('button[aria-label="Review Context module"]');
    await wait('document.getElementById("graph-edit-status").textContent !== "Validating source edit…"', "invalid contract rejected");
    assert.equal(await evaluate('document.getElementById("graph-proposal").hidden'), true);
    assert.equal(await evaluate('document.getElementById("graph-edit-status").dataset.tone'), "error");
    assert.equal(await evaluate('document.activeElement?.getAttribute("aria-label")'), "Review Context module", "rejected proposal restores keyboard focus");
    assert.equal(await evaluate(`(() => {
      const status = document.getElementById("graph-edit-status").getBoundingClientRect();
      const panel = document.getElementById("dialogue-panel").getBoundingClientRect();
      return status.top >= panel.top && status.bottom <= panel.bottom;
    })()`), true, "rejection is visible in the inspector chrome");
    const start = document.getText().indexOf('@context "story"');
    const external = new vscode.WorkspaceEdit();
    external.replace(document.uri, new vscode.Range(document.positionAt(start), document.positionAt(start + '@context "story"'.length)), '@context "story_alias"');
    assert(await vscode.workspace.applyEdit(external));
    await ready();
    await openGroup("Typed modules");
    assert.equal(await evaluate('document.querySelector(\'input[aria-label="Context module"]\').value'), "missing", "draft survives an external source edit");
    assert.equal(await evaluate('document.querySelector(\'input[aria-label="Context module"]\').closest(".writing-document-row").querySelector(".writing-conflict").hidden'), false);
    await click('button[aria-label="Reset Context module draft"]');
    assert.equal(await evaluate('document.querySelector(\'input[aria-label="Context module"]\').value'), "story_alias");
    await set('input[aria-label="Context module"]', "story");
    await apply('button[aria-label="Review Context module"]', source => source.includes('@context "story"'));
    await openGroup("Text mode");
    await click('button[aria-label="Enable rich text"]');
    await wait('!document.getElementById("graph-proposal").hidden', "rich text source proposal");
    await click("#graph-apply");
    await waitFor(() => document.getText().includes("@text rich"), "rich text enabled");
    await ready();
    await apply('button[aria-label="Disable rich text"]', source => !source.includes("@text rich"));
    await openGroup("Text bindings");
    await evaluate('Array.from(document.querySelectorAll(".writing-document-row details, details.writing-document-row")).find(detail => detail.querySelector("summary").textContent.startsWith("%{name}")).open = true');
    await wait('!!document.querySelector(\'button[aria-label="Review binding name"]\')', "existing binding opened");
    assert.equal(await evaluate('document.querySelector(\'button[aria-label="Review binding name"]\').disabled'), true, "unchanged binding does not create a draft");
    await evaluate('Array.from(document.querySelectorAll("details.writing-document-row")).find(detail => detail.querySelector("summary").textContent.startsWith("%{name}")).open = false');
    await evaluate('Array.from(document.querySelectorAll("details.writing-document-row")).find(detail => detail.querySelector("summary").textContent === "Add binding").open = true');
    await wait('!!document.querySelector(\'input[aria-label="New binding name"]\')', "binding editor opened");
    await set('input[aria-label="New binding name"]', "visitor");
    await set('select[aria-label="New binding field"]', "context.name");
    await set('select[aria-label="New binding default type"]', "boolean");
    assert.equal(await evaluate('document.querySelector(\'select[aria-label="New binding default"]\')?.tagName'), "SELECT");
    await set('select[aria-label="New binding default type"]', "number");
    assert.equal(await evaluate('document.querySelector(\'input[aria-label="New binding default"]\')?.type'), "number");
    await set('select[aria-label="New binding default type"]', "string");
    await set('textarea[aria-label="New binding default"]', "Guest");
    await evaluate('document.querySelector(\'button[aria-label="Review new binding"]\').closest("details").scrollIntoView({ block: "center" })');
    await capture("dialogue-binding-composer.png");
    await apply('button[aria-label="Review new binding"]', source => source.includes('@bind visitor context.name default "Guest"'));
    await evaluate('Array.from(document.querySelectorAll("#writing-document-settings details")).find(detail => detail.querySelector("summary").textContent.startsWith("%{visitor}")).open = true');
    await wait('!!document.querySelector(\'button[aria-label="Remove binding visitor"]\')', "saved binding editor opened");
    await apply('button[aria-label="Remove binding visitor"]', source => !source.includes("@bind visitor"));
    document = await vscode.workspace.openTextDocument(path.join(path.dirname(mainPath), "arrival.tdialogue"));
    selectedSection = "0";
    activeView = "write";
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("tua.previewDialogue");
    await ready();
    const arrival = '[data-line-id="arrival.hello"]';
    await click(arrival + " .writing-line-summary");
    await click(arrival + " .writing-presentation:not(.writing-voice) summary");
    await set(arrival + ' select[aria-label="Character chatter"]', "character");
    await click(arrival + " .writing-voice summary");
    await wait(`!!document.querySelector(${JSON.stringify(arrival + ' datalist option[value="harbor.greeting"]')})`, "cue from another dialogue");
    await set(arrival + ' input[aria-label="Voice cue"]', "harbor.greeting");
    await set(arrival + ' input[aria-label="Source recording locale"]', "fr");
    await apply(arrival + " .writing-save", source => source.includes("@speech character") && source.includes('"cue":"harbor.greeting"'));
    await click(arrival + " .writing-line-summary");
    await click(arrival + " .writing-voice summary");
    await wait(`document.querySelector(${JSON.stringify(arrival + ' select[aria-label="Associated recording"]')})?.textContent.includes("play.hello")`, "cross-dialogue recording association");
    await click(arrival + ' button[aria-label="Reuse this locale recording association on the saved line"]');
    await waitFor(() => {
      const metadata = vscode.workspace.textDocuments.find(item => item.uri.fsPath.endsWith("dialogue-localization.json"));
      return metadata && JSON.parse(metadata.getText()).associations["arrival.hello"]?.fr?.path === "src/guide.wav";
    }, "recording reused across dialogues");
  } finally {
    webview.browser.dispose();
  }
  console.log("REAL_SERVER_DIALOGUE_VOICE_AUTHORING cue discovery, audition, recording reuse, timing, chatter and document settings passed");
}

module.exports = { verifyDialogueVoiceAuthoring };
