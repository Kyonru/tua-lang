"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueProject(mainPath) {
  const folder = path.dirname(mainPath);
  const firstPath = path.join(folder,"harbor.tdialogue");
  const secondPath = path.join(folder,"lighthouse.tdialogue");
  const document = await vscode.workspace.openTextDocument(firstPath);
  await vscode.window.showTextDocument(document,{viewColumn:vscode.ViewColumn.One,preview:false});
  await vscode.commands.executeCommand("tua.dialogue.project",document.uri);
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const webview = await previewContext(port,"Dialogue Project");
  let context = webview.context;
  const evaluate = expression => webview.browser.evaluate(expression,context);
  const wait = (predicate,label) => waitFor(async()=>{
    try {
      context=await webview.browser.documentContext("Dialogue Project");
      return await evaluate(predicate);
    } catch { return false; }
  },label,15000);
  try {
    await wait('document.querySelectorAll(".file-card").length >= 2',"project file cards").catch(async error => {
      const info = await evaluate('({text:document.body.textContent.slice(0,900),mount:typeof window.tuaMountPreviewGraph, scripts:[...document.scripts].map(script=>script.src)})');
      throw new Error(error.message + ": " + JSON.stringify(info));
    });
    await evaluate('document.getElementById("expand").click()');
    await wait('[...document.querySelectorAll(".section-card strong")].some(node=>node.textContent==="arrival")',"expanded public entry");
    await wait('document.querySelectorAll(".project-route").length>=2',"cross-file connections");
    await evaluate('[...document.querySelectorAll(".file-row button")].find(node=>node.textContent.endsWith("harbor.tdialogue")).click()');
    await wait('document.getElementById("contracts").textContent.includes("Cast.Guide · Mara")',"shared typed cast");
    await evaluate('(()=>{const input=document.getElementById("search");input.value="arrival";input.dispatchEvent(new Event("input",{bubbles:true}));})()');
    await wait('document.querySelectorAll(".file-card").length===1',"section search");
    await evaluate('[...document.querySelectorAll(".section-card")].find(node=>node.querySelector("strong").textContent==="arrival").querySelector("button").click()');
    const destination = await vscode.workspace.openTextDocument(secondPath);
    await waitFor(()=>vscode.window.activeTextEditor?.document.uri.toString()===destination.uri.toString() && vscode.window.activeTextEditor.selection.active.line===destination.positionAt(destination.getText().indexOf("[arrival]")+1).line,"source navigation");
    const edit = new vscode.WorkspaceEdit();
    const entryLine = destination.positionAt(destination.getText().indexOf("@entry arrival")).line;
    edit.replace(destination.uri,new vscode.Range(entryLine,0,entryLine+1,0),"");
    assert(await vscode.workspace.applyEdit(edit));
    await evaluate('(()=>{const input=document.getElementById("search");input.value="";input.dispatchEvent(new Event("input",{bubbles:true}));})()');
    await wait('document.getElementById("map-status").textContent.includes("unresolved routes")',"dirty-buffer missing public entry refresh");
    await vscode.commands.executeCommand("undo");
    await wait('!document.getElementById("map-status").textContent.includes("unresolved routes")',"restored cross-file route");
    const extra = vscode.Uri.file(path.join(folder,"extra.tdialogue"));
    await vscode.workspace.fs.writeFile(extra,Buffer.from("@dialogue 1\n@document extra\n[start]\n// @id extra.line\n: Extra (end)\n"));
    await wait('document.getElementById("summary").textContent.includes("3 files")',"closed file creation refresh");
    await vscode.workspace.fs.delete(extra);
    await wait('document.getElementById("summary").textContent.includes("2 files")',"closed file deletion refresh");
    if (process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) {
      fs.mkdirSync(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS,{recursive:true});
      await vscode.commands.executeCommand("notifications.clearAll");
      await vscode.commands.executeCommand("workbench.action.closeSidebar");
      await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
      await vscode.commands.executeCommand("workbench.action.focusSecondEditorGroup");
      await evaluate('document.getElementById("fit").click()');
      await evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))");
      const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const page = await BrowserSession.connect(targets.find(target=>target.type==="page").webSocketDebuggerUrl);
      try {
        const shot = await page.send("Page.captureScreenshot",{format:"png"});
        fs.writeFileSync(path.join(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS,"dialogue-project.png"),Buffer.from(shot.data,"base64"));
      } finally { page.dispose(); }
    }
  } finally {
    webview.browser.dispose();
  }
  console.log("REAL_SERVER_DIALOGUE_PROJECT file groups, cross-file edges, cast, search, source navigation and overlay refresh passed");
}

module.exports = { verifyDialogueProject };
