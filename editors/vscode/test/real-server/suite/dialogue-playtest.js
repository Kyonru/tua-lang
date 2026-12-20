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
    await evaluateReader('(() => { const select = document.getElementById("reader-locale"); select.value=""; select.dispatchEvent(new Event("change")); })()');
    await waitReader('document.querySelector(\'[data-section="1"] .speech\')?.textContent.includes("Hello") && !document.querySelector(\'[data-section="1"] .speech .localized-value\')', "authored reader fallback");
  } finally { reader.browser.dispose(); }
  console.log("REAL_SERVER_DIALOGUE_PLAYTEST locale, voice, events, live locals, choices, waits, simulated actions, transcript, stale source and restart passed");
}

module.exports={verifyDialoguePlaytest};
