"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialoguePlaytest(mainPath) {
  const document = await vscode.workspace.openTextDocument(path.join(path.dirname(mainPath),"scene.tdialogue"));
  await vscode.window.showTextDocument(document,{viewColumn:vscode.ViewColumn.One,preview:false});
  await vscode.commands.executeCommand("tua.dialogue.playtest",document.uri);
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const webview = await previewContext(port,"Dialogue Playtest");
  let context = webview.context;
  const evaluate = expression => webview.browser.evaluate(expression,context);
  const click = selector => evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
  const set = (id,value) => evaluate(`document.getElementById(${JSON.stringify(id)}).value=${JSON.stringify(value)}`);
  const wait = (predicate,label) => waitFor(async()=>{
    try {
      context=await webview.browser.documentContext("Dialogue Playtest");
      return await evaluate(predicate);
    } catch { return false; }
  },label,15000);
  async function capture(name) {
    if (!process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) return;
    fs.mkdirSync(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS,{recursive:true});
    await vscode.commands.executeCommand("notifications.clearAll");
    await vscode.commands.executeCommand("workbench.action.closeSidebar");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    const targets=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page=await BrowserSession.connect(targets.find(target=>target.type==="page").webSocketDebuggerUrl);
    try {
      const shot=await page.send("Page.captureScreenshot",{format:"png"});
      fs.writeFileSync(path.join(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS,name),Buffer.from(shot.data,"base64"));
    } finally { page.dispose(); }
  }
  try {
    await wait('!document.getElementById("start").disabled',"playtest setup").catch(async error => {
      const details = await evaluate('({status:document.getElementById("session-status")?.textContent,text:document.body.textContent.slice(0,900)})');
      throw new Error(error.message + ": " + JSON.stringify(details));
    });
    assert.deepEqual(await evaluate('JSON.parse(document.getElementById("mock").value)'), { context: { name: "", open: false }, locals: { visits: 0 }, args: {} });
    await wait('(() => { const layer = document.querySelector("#mock").previousElementSibling; return layer.textContent === document.getElementById("mock").value && ["key", "string", "number", "keyword"].every(kind => layer.querySelector(".mock-json-" + kind)); })()', "highlighted setup JSON");
    await set("mock", '{"context":{"name":"Edited","open":true},"locals":{"visits":1}}');
    await click("#format-mock");
    assert.equal(await evaluate('document.getElementById("mock").value'), JSON.stringify({ context: { name: "Edited", open: true }, locals: { visits: 1 } }, null, 2));
    await click("#reset-mock");
    await capture("dialogue-playtest-setup.png");
    await set("mock",'{"context":{"name":"Ada","open":true},"locals":{"visits":0},"args":{}}');
    await set("locale","fr");
    await click("#start");
    await wait('document.getElementById("text").textContent==="Bonjour, Ada. Visites : 0."',"localized first line");
    await wait('document.getElementById("text").style.fontFamily.includes("TuaPlaytestFont1")', "playtest assigned font");
    await wait('document.fonts.load("17px TuaPlaytestFont1").then(fonts => fonts.length > 0 && fonts.every(font => font.status === "loaded"))', "playtest font loaded").catch(async error => {
      const detail = await evaluate('({ fonts: [...document.fonts].map(font => ({ family:font.family,status:font.status })), style:document.getElementById("text").style.fontFamily, csp:document.querySelector("meta[http-equiv]").content })');
      throw new Error(error.message + ": " + JSON.stringify(detail) + " " + JSON.stringify(webview.browser.errors));
    });
    await wait('document.getElementById("voice-cue").textContent.includes("harbor.greeting")',"voice cue inspection");
    await evaluate('document.getElementById("voice").open=true');
    await click("#reveal");
    await wait('document.getElementById("event-count").textContent==="1 event"',"event delivery");
    await capture("dialogue-playtest-reader.png");
    await click("#advance");
    await wait('document.querySelectorAll("#choices button").length===2',"choice presentation");
    assert(await evaluate('document.querySelector("#choices button span").style.fontFamily.includes("TuaPlaytestFont0")'));
    assert(await evaluate('document.querySelector("#choices button").disabled'));
    await click('.tabs [data-pane="live"]');
    await wait('document.querySelector("#context").previousElementSibling.querySelector(".mock-json-string") && document.querySelector("#locals").previousElementSibling.querySelector(".mock-json-number")', "highlighted live records");
    await set("locals",'{"visits":1}');
    await click("#apply-locals");
    await wait('!document.querySelector("#choices button").disabled',"choice enabled by live locals");
    await click('.tabs [data-pane="play"]');
    await capture("dialogue-playtest-choices.png");
    await click("#choices button");
    await wait('!document.getElementById("wait").hidden',"timed wait");
    await click("#finish-wait");
    await wait('!document.getElementById("action").hidden',"action outcome");
    await wait('document.getElementById("action-payload").textContent.includes("harbor")',"action payload");
    await click("#pending");
    await wait('document.getElementById("action-status").textContent==="Simulated pending"',"mock asynchronous action");
    await click("#failure");
    await wait('document.getElementById("text").textContent==="Revenez plus tard."',"failure route");
    await wait('document.getElementById("history").textContent.includes("Suivre le guide.")',"choice and dialogue transcript");
    await capture("dialogue-playtest-results.png");
    await click('.tabs [data-pane="effects"]');
    await capture("dialogue-playtest-effects.png");
    const edit=new vscode.WorkspaceEdit();
    edit.insert(document.uri,new vscode.Position(0,0),"// test edit\n");
    assert(await vscode.workspace.applyEdit(edit));
    await wait('document.getElementById("session-status").textContent.includes("Project source changed")',"source edit invalidates session");
    await vscode.window.showTextDocument(document,{viewColumn:vscode.ViewColumn.One,preview:false});
    await vscode.commands.executeCommand("undo");
    await click("#start");
    await wait('document.getElementById("text").textContent==="Bonjour, Ada. Visites : 0." && !document.getElementById("advance").disabled',"restart independent playtest state");
    assert.equal(await evaluate('document.getElementById("event-count").textContent'),"0 events");
  } finally { webview.browser.dispose(); }
  await vscode.workspace.getConfiguration("tua").update("preview.enabled", true, vscode.ConfigurationTarget.Workspace);
  await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("tua.previewDialogue");
  const reader = await previewContext(port, "Dialogue Preview");
  try {
    const evaluateReader = async expression => reader.browser.evaluate(expression, await reader.browser.documentContext("Dialogue Preview"));
    const waitReader = (expression, label) => waitFor(async () => {
      try { return await evaluateReader(expression); } catch { return false; }
    }, label, 15000);
    await waitReader('!!document.getElementById("reader-locale")', "reader locale selector");
    const template = { context: { name: null, open: null }, locals: { visits: null }, args: {} };
    assert.deepEqual(await evaluateReader('JSON.parse(document.getElementById("mock-context").value)'), template);
    await evaluateReader('document.querySelector(".mock-controls").open = true');
    await waitReader('(() => { const field = document.getElementById("mock-context"), layer = field.previousElementSibling; return layer.textContent === field.value && layer.querySelector(".mock-json-key")?.textContent === JSON.stringify("context") && layer.querySelector(".mock-json-keyword")?.textContent === "null"; })()', "highlighted preview template");
    const draft = JSON.stringify({ context: { name: "<img src=x>", open: false, visits: 12 }, locals: {}, args: {} }, null, 2);
    await evaluateReader(`(() => { const field = document.getElementById("mock-context"); field.value = ${JSON.stringify(draft)}; field.dispatchEvent(new Event("input", {bubbles:true})); })()`);
    await waitReader('(() => { const layer = document.getElementById("mock-context").previousElementSibling; return layer.querySelector(".mock-json-string")?.textContent.includes("<img src=x>") && layer.querySelector(".mock-json-number")?.textContent === "12" && layer.querySelector(".mock-json-keyword")?.textContent === "false" && !layer.querySelector("img"); })()', "literal text and token highlighting during typing");
    assert(await evaluateReader('(() => { const layer = document.getElementById("mock-context").previousElementSibling; return new Set(["key", "string", "number", "keyword"].map(kind => getComputedStyle(layer.querySelector(".mock-json-" + kind)).color)).size >= 3; })()'));
    const longDraft = JSON.stringify({ context: Object.fromEntries(Array.from({ length: 35 }, (_, index) => ["item" + index, "a".repeat(150)])) }, null, 2);
    await evaluateReader(`(() => { const field = document.getElementById("mock-context"); field.value = ${JSON.stringify(longDraft)}; field.dispatchEvent(new Event("input", {bubbles:true})); })()`);
    await waitReader('document.getElementById("mock-context").previousElementSibling.textContent === document.getElementById("mock-context").value', "long JSON highlighted");
    await evaluateReader('(() => { const field = document.getElementById("mock-context"); field.scrollTop = field.scrollHeight; field.scrollLeft = field.scrollWidth; })()');
    await waitReader('(() => { const field = document.getElementById("mock-context"), layer = field.previousElementSibling; return field.scrollTop > 0 && field.scrollLeft > 0 && Math.abs(field.scrollTop - layer.scrollTop) <= 1 && Math.abs(field.scrollLeft - layer.scrollLeft) <= 1; })()', "highlight scroll remains aligned");
    await evaluateReader('document.getElementById("reset-mock").click()');
    await evaluateReader(`document.getElementById("mock-context").value = '{"context":{"name":"Edited","open":true},"locals":{"visits":1}}'; document.getElementById("format-mock").click()`);
    assert.equal(await evaluateReader('document.getElementById("mock-context").value'), JSON.stringify({ context: { name: "Edited", open: true }, locals: { visits: 1 } }, null, 2));
    await evaluateReader('document.getElementById("reset-mock").click()');
    assert.deepEqual(await evaluateReader('JSON.parse(document.getElementById("mock-context").value)'), template);
    await evaluateReader(`document.getElementById("mock-context").value = '{"context":{"name":"Ada","open":true},"locals":{"visits":1}}'; document.getElementById("apply-mock").click()`);
    await waitReader('document.getElementById("mock-status").textContent === "Applied mock context" && document.querySelector(".mock-controls").open', "mock editor stays open after applying");
    await evaluateReader('document.getElementById("clear-mock").click()');
    await waitReader('document.getElementById("mock-status").textContent.includes("authored view")', "mock evaluation cleared");
    await evaluateReader('document.querySelector(".mock-controls").open = false');
    await evaluateReader(`document.querySelector('.section-list [data-select-section="1"]').click()`);
    await evaluateReader('(() => { const select = document.getElementById("reader-locale"); select.value="fr"; select.dispatchEvent(new Event("change")); })()');
    await waitReader('document.querySelector(\'[data-section="1"] .speech .localized-value\')?.textContent.includes("Bonjour") && !document.querySelector(\'[data-section="1"]\').hidden', "localized reader line and retained section");
    assert(await evaluateReader('document.querySelector(\'[data-section="1"]\').textContent.includes("Suivre le guide.")'));
    assert(await evaluateReader(`!!document.querySelector('[data-section="1"] .speech .dialogue-font-1')`));
    assert(await evaluateReader('document.querySelector(\'[data-section="1"]\').textContent.includes("Visitez une première fois.")'));
    assert.equal(await evaluateReader(`document.querySelector('[data-section="1"] .reply').querySelectorAll('details').length`), 1);
    await evaluateReader(`document.querySelector('[data-section="1"] .route-details summary').click()`);
    assert(await evaluateReader(`document.querySelector('[data-section="1"] .route-details[open]').textContent.includes('Visit once first.')`));
    await evaluateReader(`document.querySelector('[data-section="1"] .route-details summary').click()`);
    await capture("dialogue-reader-localized.png");
    await evaluateReader('document.getElementById("reset-mock").click(); document.querySelector(".mock-controls").open = true');
    await evaluateReader("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
    await capture("dialogue-preview-mock-template.png");
    const workbench = vscode.workspace.getConfiguration("workbench");
    const previousTheme = workbench.inspect("colorTheme").workspaceValue;
    try {
      await workbench.update("colorTheme", "Light Modern", vscode.ConfigurationTarget.Workspace);
      await waitReader('document.body.classList.contains("vscode-light") && document.querySelector(".mock-json-key")', "light highlighted JSON");
      await capture("dialogue-preview-mock-light.png");
      await workbench.update("colorTheme", "Default High Contrast", vscode.ConfigurationTarget.Workspace);
      await waitReader('document.body.classList.contains("vscode-high-contrast") && document.querySelector(".mock-json-key")', "high contrast highlighted JSON");
      await capture("dialogue-preview-mock-high-contrast.png");
    } finally {
      await workbench.update("colorTheme", previousTheme, vscode.ConfigurationTarget.Workspace);
    }
    await evaluateReader('document.querySelector(".mock-controls").open = false');
    await evaluateReader('(() => { const select = document.getElementById("reader-locale"); select.value=""; select.dispatchEvent(new Event("change")); })()');
    await waitReader('document.querySelector(\'[data-section="1"] .speech\')?.textContent.includes("Hello") && !document.querySelector(\'[data-section="1"] .speech .localized-value\')', "authored reader fallback");
  } finally { reader.browser.dispose(); }
  console.log("REAL_SERVER_DIALOGUE_PLAYTEST locale, voice, events, live locals, choices, waits, simulated actions, transcript, stale source and restart passed");
}

module.exports={verifyDialoguePlaytest};
