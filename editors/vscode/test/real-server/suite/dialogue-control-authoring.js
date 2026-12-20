"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueControlAuthoring(mainPath) {
  const sourcePath = path.join(path.dirname(mainPath), "control-authoring.tdialogue");
  const source = '@dialogue 1\n@document graph.test\n@context "graph_context"\n@actions "graph_actions"\n[start]\n// @id graph.hello\n: Hello.\n// @id graph.go\n-> Continue [target:start]\n// @id graph.stay\n-> Stay [target:start]\n[unused]\n// @id graph.bye\n: Goodbye. (end)\n';
  fs.writeFileSync(sourcePath, source);
  fs.writeFileSync(path.join(path.dirname(mainPath), "graph_context.tua"), 'return Dialogue.context({ actions = require("graph_actions"), facts = Save.shape(Save.record({ ready = Save.boolean(false) })), locals = Save.shape(Save.record({ visits = Save.number(0) })) })\n');
  fs.writeFileSync(path.join(path.dirname(mainPath), "graph_actions.tua"), 'return Dialogue.actions({ purchase = { payload = Save.shape(Save.record({ item = Save.string("") })), effect = "presentation" } })\n');
  const document = await vscode.workspace.openTextDocument(sourcePath);
  await vscode.workspace.getConfiguration("tua").update("preview.enabled", true, vscode.ConfigurationTarget.Workspace);
  await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
  await waitFor(() => {
    const diagnostics = vscode.languages.getDiagnostics(document.uri);
    return diagnostics.some(diagnostic => diagnostic.message.includes("unreachable")) &&
      diagnostics.every(diagnostic => diagnostic.severity !== vscode.DiagnosticSeverity.Error);
  }, "typed dialogue fixture checked");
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
        document.querySelector(".workspace-header")?.dataset.documentVersion === ${JSON.stringify(String(document.version))} &&
        !document.getElementById("graph-write-panel").inert;
    })()`, "dialogue graph cards").catch(async error => {
      const details = await evalView(`({ version: document.querySelector(".workspace-header")?.dataset.documentVersion, nodes: document.querySelectorAll(".dialogue-node").length, map: document.getElementById("dialogue-graph")?.textContent })`);
      throw new Error(error.message + ": " + JSON.stringify(details) + "; " + JSON.stringify(webview.browser.errors));
    });
    await evalView('if (document.getElementById("dialogue-panel").hidden) document.getElementById("graph-toggle-tools").click()');
  };
  try {
    const beforeControl = document.getText();
    await openTools();
    await click('[data-graph-tab="write"]');
    async function newControl(kind, label) {
      await click("#writing-new-section");
      await set("#writing-control-label", label);
      await set("#writing-control-kind", kind);
    }
    async function requestReview(result, selector = "#writing-control-review") {
      // The initial project scan can replace a webview while its draft is
      // being validated. The draft survives; issue the review in the new view.
      let requestedContext;
      let requestedAt = 0;
      await waitFor(async () => {
        try {
          context = await webview.browser.documentContext("Dialogue Preview");
          if (await evalView(result)) return true;
          if (context === requestedContext) {
            const status = await evalView('document.getElementById("graph-edit-status").textContent');
            if (status || Date.now() - requestedAt < 500) return false;
          }
          const clicked = await evalView(`(() => {
            const button = document.querySelector(${JSON.stringify(selector)});
            if (!button || button.disabled || button.closest("[hidden], [inert]")) return false;
            button.click();
            return true;
          })()`);
          if (clicked) {
            requestedContext = context;
            requestedAt = Date.now();
          }
          return false;
        } catch { return false; }
      }, "control review result", 15000).catch(async error => {
        throw new Error(error.message + ": " + await evalView('document.getElementById("graph-edit-status").textContent'));
      });
    }
    async function reviewControl(expected, selector, proposal = expected) {
      await requestReview('!document.getElementById("graph-proposal").hidden', selector);
      assert.match(await evalView('document.getElementById("graph-after").textContent'), proposal);
      await click("#graph-apply");
      await waitFor(() => expected.test(document.getText()), "control source applied");
      await openTools();
      await click('[data-graph-tab="write"]');
    }
    await newControl("wait", "delay");
    await set("#writing-control-duration", "1.25");
    await set("#writing-control-target", "unused");
    await reviewControl(/@wait 1\.25 \[target:unused\]/);
    await wait('document.getElementById("graph-selected").textContent === "delay" && document.getElementById("writing-control-duration").value === "1.25"', "new control section selected");
    await set("#writing-control-duration", "2");
    await set("#writing-control-target", "start");
    await reviewControl(/@wait 2 \[target:start\]/);
    await newControl("branch", "gate");
    await set("#writing-control-condition", "context.missing");
    await requestReview('document.getElementById("graph-edit-status").textContent.includes("missing") && document.getElementById("graph-proposal").hidden');
    assert(!document.getText().includes("[gate]"));
    await set("#writing-control-condition", "context.ready and locals.visits > 0");
    await set("#writing-control-yes", "delay");
    await set("#writing-control-no", "unused");
    await reviewControl(/@branch context\.ready and locals\.visits > 0 \[target:delay\] \[else:unused\]/);
    await newControl("action", "buy");
    await set("#writing-control-action", "purchase");
    await set("#writing-control-payload", '{"item":"shell"}');
    await set("#writing-control-yes", "gate");
    await set("#writing-control-no", "start");
    await reviewControl(/@action purchase \[id:graph\.test\.buy\.action\] \[success:gate\] \[failure:start\] \{"item":"shell"\}/);
    await wait('document.getElementById("graph-selected").textContent === "buy"', "selected action section");
    await set("#writing-control-payload", '{"item":"pearl"}');
    await set("#writing-control-no", "unused");
    await reviewControl(/@action purchase \[id:graph\.test\.buy\.action\] \[success:gate\] \[failure:unused\] \{"item":"pearl"\}/);
    async function captureScreenshot(name) {
      if (process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) {
        fs.mkdirSync(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, { recursive: true });
        const all = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
        const page = await BrowserSession.connect(all.find(target => target.type === "page").webSocketDebuggerUrl);
        try {
          const shot = await page.send("Page.captureScreenshot", { format: "png" });
          fs.writeFileSync(path.join(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, name), Buffer.from(shot.data, "base64"));
        } finally { page.dispose(); }
      }
    }
    await captureScreenshot("dialogue-control-authoring.png");
    await newControl("dialogue", "ending");
    await set("#writing-control-text", "The end.");
    await reviewControl(/\[ending\][\s\S]*The end\. \(end\)/);
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    for (let index = 0; index < 6; index++) await vscode.commands.executeCommand("undo");
    await waitFor(() => document.getText() === beforeControl, "undo control section edits");
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    const row = '.writing-choice[data-choice-id="graph.go"]';
    const review = row + " .writing-choice-actions .writing-save";
    const visible = row + ' input[aria-label="Visible when"]';
    const enabled = row + ' input[aria-label="Enabled when"]';
    const reason = row + ' textarea[aria-label="Disabled explanation"]';
    const fallback = row + ' select[aria-label="Fallback destination"]';
    async function openRules() {
      await evalView(`(() => {
        const row = document.querySelector(${JSON.stringify(row)});
        if (row.querySelector(".writing-choice-editor").hidden) row.querySelector(".writing-route").click();
        row.querySelector(".writing-choice-rules").open = true;
      })()`);
    }
    await openRules();
    const builder = row + " .writing-choice-rule-fields > div:first-child .writing-condition-builder";
    await click(builder + " summary");
    const field = builder + " label:first-child select";
    await wait(`document.querySelector(${JSON.stringify(field)}).options.length > 1`, "typed field picker");
    await set(field, "context.ready");
    await click(builder + " button");
    assert.equal(await evalView(`document.querySelector(${JSON.stringify(visible)}).value`), "context.ready == true");
    await set(enabled, "context.missing");
    await set(reason, "Visit again later.");
    await set(fallback, "unused");
    await requestReview('document.getElementById("graph-edit-status").textContent.includes("missing") && document.getElementById("graph-proposal").hidden', review);
    assert.equal(document.getText(), beforeControl);
    await set(enabled, "locals.visits >= 2");
    await set(fallback, "");
    await requestReview('document.getElementById("graph-edit-status").textContent.includes("@fallback") && document.getElementById("graph-proposal").hidden', review);
    assert.equal(document.getText(), beforeControl);
    await set(fallback, "unused");
    await reviewControl(/@visible context.ready == true[\s\S]*@enabled locals.visits >= 2[\s\S]*@reason Visit again later\.[\s\S]*@fallback unused/, review);
    const reasonId = document.getText().match(/\/\/ @id ([^\r\n]+)\r?\n@reason Visit again later\./)[1];
    await openRules();
    assert.equal(await evalView(`document.querySelector(${JSON.stringify(fallback)}).value`), "unused");
    assert.equal(await evalView(`document.querySelector(${JSON.stringify(enabled)}).value`), "locals.visits >= 2");
    await captureScreenshot("dialogue-choice-rules.png");
    await set(reason, "Come back tomorrow.");
    await set(fallback, "start");
    await reviewControl(/@reason Come back tomorrow\.[\s\S]*@fallback start/, review, /Come back tomorrow\.[\s\S]*start/);
    assert(document.getText().includes("// @id " + reasonId + "\n@reason Come back tomorrow."));
    await openRules();
    await set(visible, "");
    await set(enabled, "");
    await set(reason, "");
    await set(fallback, "");
    await requestReview('!document.getElementById("graph-proposal").hidden', review);
    await click("#graph-apply");
    await waitFor(() => document.getText() === beforeControl, "clear choice rules and group fallback");
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    for (let index = 0; index < 3; index++) await vscode.commands.executeCommand("undo");
    await waitFor(() => document.getText() === beforeControl, "undo all choice rule edits");
  } finally {
    webview.browser.dispose();
  }
  console.log("REAL_SERVER_DIALOGUE_CONTROL_AUTHORING creation, typed choice rules, validation, editing and undo passed");
}

module.exports = { verifyDialogueControlAuthoring };
