"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueControlAuthoring(mainPath) {
  const sourcePath = path.join(path.dirname(mainPath), "control-authoring.tdialogue");
  const source = '@dialogue 1\n@text rich\n@document graph.test\n@context "graph_context"\n@actions "graph_actions"\n@events "graph_events"\n@character Guide "Guide"\n@bind ready context.ready\n[start]\n// @id graph.hello\n: Hello.\n// @id graph.go\n-> Continue [target:start]\n// @id graph.stay\n-> Stay [target:start]\n[unused]\n// @id graph.bye\n: Goodbye. (end)\n';
  fs.writeFileSync(sourcePath, source);
  fs.writeFileSync(path.join(path.dirname(mainPath), "graph_context.tua"), 'return Dialogue.context({ actions = require("graph_actions"), events = require("graph_events"), facts = Save.shape(Save.record({ ready = Save.boolean(false) })), locals = Save.shape(Save.record({ visits = Save.number(0) })) })\n');
  fs.writeFileSync(path.join(path.dirname(mainPath), "graph_actions.tua"), 'return Dialogue.actions({ purchase = { payload = Save.shape(Save.record({ item = Save.string("") })), effect = "presentation" }, dispatch = { payload = Save.shape(Save.record({ count = Save.number(0), item = Save.record({ id = Save.string(""), urgent = Save.boolean(false) }) })), effect = "presentation" } })\n');
  fs.writeFileSync(path.join(path.dirname(mainPath), "graph_events.tua"), 'return Dialogue.events({ reward = Save.shape(Save.record({ coins = Save.number(0), item = Save.record({ id = Save.string("") }), bonus = Save.optional(Save.boolean(false)), tags = Save.optional(Save.array(Save.string())) })) })\n');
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
      const names = { wait: "wait", branch: "conditional branch", action: "host action", dialogue: "dialogue section" };
      await click("#writing-step-menu > summary");
      await wait('document.getElementById("writing-step-results").childElementCount > 0', "step picker populated");
      await set("#writing-step-search", names[kind]);
      await click('button[aria-label="Add ' + names[kind] + '"]');
      await set("#writing-control-label", label);
      assert.equal(await evalView('document.getElementById("writing-control-kind").value'), kind);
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
    // A newer preview may replace the old document before the applied-edit
    // message reaches its script. Verify that the new view still restores
    // the newly created section and clears the completed draft.
    await evalView(`window.addEventListener("message", event => {
      if (event.data?.type === "dialogueGraphApplied") event.stopImmediatePropagation();
    }, true)`);
    await reviewControl(/@wait 1\.25 \[target:unused\]/);
    await wait('document.getElementById("graph-selected").textContent === "delay" && document.getElementById("writing-control-duration").value === "1.25"', "new control section selected");
    await set("#writing-control-duration", "2");
    await set("#writing-control-target", "start");
    await reviewControl(/@wait 2 \[target:start\]/);
    await newControl("branch", "gate");
    await set("#writing-control-condition", "context.missing");
    await requestReview('document.getElementById("graph-edit-status").textContent.includes("missing") && document.getElementById("graph-proposal").hidden');
    assert(!document.getText().includes("[gate]"));
    const branchBuilder = "#writing-control-condition-fields .writing-condition-builder";
    await click(branchBuilder + " summary");
    await wait(`document.querySelector(${JSON.stringify(branchBuilder + " label:first-child select")}).options.length > 1`, "branch condition field picker");
    await set(branchBuilder + " label:first-child select", "context.ready");
    await click(branchBuilder + " button");
    assert.equal(await evalView('document.getElementById("writing-control-condition").value'), "context.ready == true");
    await set("#writing-control-condition", "context.ready and locals.visits > 0");
    await set("#writing-control-yes", "delay");
    await set("#writing-control-no", "unused");
    await reviewControl(/@branch context\.ready and locals\.visits > 0 \[target:delay\] \[else:unused\]/);
    await newControl("action", "buy");
    await set("#writing-control-action", "purchase");
    await wait('!!document.querySelector(\'input[aria-label="Payload item"]\')', "typed action field");
    assert.equal(await evalView('document.getElementById("writing-control-review").disabled'), true, "required payload fields are indicated before review");
    assert.match(await evalView('document.querySelector(".dialogue-payload-editor .writing-presentation-issue").textContent'), /required field item/);
    await set('input[aria-label="Payload item"]', "shell");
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
          await vscode.commands.executeCommand("notifications.clearAll");
          const shot = await page.send("Page.captureScreenshot", { format: "png" });
          fs.writeFileSync(path.join(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, name), Buffer.from(shot.data, "base64"));
        } finally { page.dispose(); }
      }
    }
    await captureScreenshot("dialogue-control-authoring.png");
    await newControl("action", "dispatch");
    await set("#writing-control-action", "dispatch");
    await click('#writing-control-action-fields .dialogue-payload-modes button:first-child');
    await wait('!!document.querySelector(\'input[aria-label="Payload item.id"]\')', "nested action fields");
    await set('input[aria-label="Payload count"]', "3");
    await set('input[aria-label="Payload item.id"]', "map");
    await set('select[aria-label="Payload item.urgent"]', "true");
    await set("#writing-control-id", "graph.dispatch");
    await set("#writing-control-yes", "gate");
    await set("#writing-control-no", "start");
    assert.equal(await evalView(`(() => {
      const panel = document.getElementById("dialogue-panel");
      const form = document.querySelector("#writing-control-action-fields");
      const width = panel.style.width;
      panel.style.width = "275px";
      const fits = form.scrollWidth <= form.clientWidth + 1;
      panel.style.width = width;
      return fits;
    })()`), true, "typed action fields fit a narrow inspector");
    await evalView('document.querySelector("#writing-control-action-fields").scrollIntoView({block:"center"})');
    await captureScreenshot("dialogue-typed-action-form.png");
    if (process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) {
      await vscode.commands.executeCommand("workbench.action.toggleSidebarVisibility");
      await click("#expand-dialogue");
      await wait('document.querySelector(".reader-layout").classList.contains("dialogue-only")', "expanded authoring layout");
      await evalView('document.getElementById("writing-control-editor").scrollIntoView({block:"start"})');
      await captureScreenshot("dialogue-typed-action-expanded.png");
      const config = vscode.workspace.getConfiguration("workbench");
      const previousTheme = config.inspect("colorTheme").workspaceValue;
      try {
        await config.update("colorTheme", "Light Modern", vscode.ConfigurationTarget.Workspace);
        await wait('document.body.classList.contains("vscode-light")', "light action form theme");
        await captureScreenshot("dialogue-typed-action-light.png");
        await config.update("colorTheme", "Default High Contrast", vscode.ConfigurationTarget.Workspace);
        await wait('document.body.classList.contains("vscode-high-contrast")', "high contrast action form theme");
        await captureScreenshot("dialogue-typed-action-high-contrast.png");
      } finally {
        await config.update("colorTheme", previousTheme, vscode.ConfigurationTarget.Workspace);
      }
      await click("#expand-dialogue");
      await vscode.commands.executeCommand("workbench.action.toggleSidebarVisibility");
      await wait('document.getElementById("writing-control-id").value === "graph.dispatch"', "expanded form preserves draft");
    }
    await click("#writing-control-action-source");
    await waitFor(() => vscode.window.activeTextEditor?.document.fileName.endsWith("graph_actions.tua"), "action definition navigation");
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    await openTools();
    await reviewControl(/@action dispatch \[id:graph\.dispatch\] \[success:gate\] \[failure:start\] \{"count":3,"item":\{"id":"map","urgent":true\}\}/);
    await set("#writing-control-id", "graph.dispatch.renamed");
    await reviewControl(/@action dispatch \[id:graph\.dispatch\.renamed\]/);
    await newControl("dialogue", "ending");
    await set("#writing-control-speaker", "Guide");
    await set("#writing-control-text", "The end. ");
    await evalView('document.getElementById("writing-control-text").focus(); document.getElementById("writing-control-text").setSelectionRange(9, 9)');
    await wait('!document.getElementById("writing-insert-binding").hidden', "binding insertion picker");
    await set("#writing-insert-binding", "ready");
    await wait('document.getElementById("writing-control-text").value === "The end. %{ready}"', "binding inserted through the compiler");
    await reviewControl(/\[ending\][\s\S]*Guide: The end\. %\{ready\} \(end\)/);
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    for (let index = 0; index < 8; index++) await vscode.commands.executeCommand("undo");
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
    await openTools();
    await set("#section-picker", "0");
    await click('[data-graph-tab="write"]');
    await click("#writing-step-menu > summary");
    await wait('document.getElementById("writing-step-results").childElementCount > 0', "notification step picker");
    assert.equal(await evalView('document.querySelectorAll(".writing-step-group").length'), 2, "step picker separates in-section and standalone steps");
    await evalView('document.getElementById("writing-step-search").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }))');
    assert.equal(await evalView('document.activeElement.getAttribute("aria-label")'), "Add dialogue line", "step picker keyboard navigation");
    await evalView('document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))');
    assert.equal(await evalView('document.getElementById("writing-step-menu").open'), false, "escape closes picker");
    await click("#writing-step-menu > summary");
    await wait('document.activeElement.id === "writing-step-search"', "step picker focus restored");
    assert.equal(await evalView(`(() => {
      const panel = document.getElementById("dialogue-panel");
      const menu = document.querySelector(".writing-step-popover");
      const width = panel.style.width;
      panel.style.width = "275px";
      window.dispatchEvent(new Event("resize"));
      const bounds = menu.getBoundingClientRect();
      const fits = menu.scrollWidth <= menu.clientWidth + 1 && bounds.top >= 0 && bounds.bottom <= innerHeight && bounds.right <= innerWidth;
      panel.style.width = width;
      window.dispatchEvent(new Event("resize"));
      return fits;
    })()`), true, "step menu fits a narrow inspector");
    await captureScreenshot("dialogue-step-menu-all.png");
    await set("#writing-step-search", "event");
    await captureScreenshot("dialogue-step-menu.png");
    await click('button[aria-label="Add notification"]');
    const notificationRow = '[data-line-id="graph.hello"] .writing-notifications';
    const composer = notificationRow + " .writing-notification-form";
    await wait(`!!document.querySelector(${JSON.stringify(composer + ' input[aria-label="Payload item.id"]')})`, "typed event form");
    await set(composer + ' input[aria-label="Payload coins"]', "2");
    await set(composer + ' input[aria-label="Payload item.id"]', "shell");
    await set(composer + ' select[aria-label="Payload bonus"]', "true");
    await click(composer + ' button[aria-label="Omit payload bonus"]');
    assert.equal(await evalView(`document.querySelector(${JSON.stringify(composer + ' select[aria-label="Payload bonus"]')}).value`), "", "optional field can be omitted");
    await set(composer + ' select[aria-label="Payload bonus"]', "true");
    await set(composer + ' select[aria-label="Notification anchor"]', "revealed");
    await set(composer + ' input[aria-label="Notification delay (seconds)"]', "0.25");
    assert.equal(await evalView(`(() => {
      const panel = document.getElementById("dialogue-panel");
      const form = document.querySelector(${JSON.stringify(composer)});
      const width = panel.style.width;
      panel.style.width = "275px";
      const fits = form.scrollWidth <= form.clientWidth + 1;
      panel.style.width = width;
      return fits;
    })()`), true, "notification form fits a narrow inspector");
    await evalView(`document.querySelector(${JSON.stringify(composer)}).scrollIntoView({block:"center"})`);
    await captureScreenshot("dialogue-notification-form.png");
    await click(composer + ' button[aria-label="Open event definition"]');
    await waitFor(() => vscode.window.activeTextEditor?.document.fileName.endsWith("graph_events.tua"), "event definition navigation");
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    await openTools();
    await reviewControl(/@emit revealed 0\.25 reward \[id:graph\.test\.start\.event\] \{"bonus":true,"coins":2,"item":\{"id":"shell"\}\}/, composer + ' button[aria-label="Review notification"]');
    async function showNotifications() {
      await wait(`!!document.querySelector(${JSON.stringify(notificationRow)})`, "notification inspector");
      await evalView(`(() => { const detail = document.querySelector(${JSON.stringify(notificationRow)}); if (detail.hidden) detail.closest(".writing-line").querySelector(".writing-line-summary").click(); detail.open = true; })()`);
      await wait(`!!document.querySelector(${JSON.stringify(notificationRow + " .writing-notification-row")})`, "saved notification rows");
    }
    await showNotifications();
    await click(notificationRow + ' button[aria-label="Edit reward notification 1"]');
    await set(composer + ' input[aria-label="Stable notification ID"]', "graph.reward.changed");
    await set(composer + ' input[aria-label="Notification delay (seconds)"]', "0.5");
    await click(composer + " .dialogue-payload-modes button:last-child");
    await set(composer + ' textarea[aria-label="Typed event payload (JSON)"]', '{"coins":1,"coins":2,"item":{"id":"shell"}}');
    assert.equal(await evalView(`document.querySelector(${JSON.stringify(composer + ' button[aria-label="Review notification"]')}).disabled`), true, "duplicate JSON key blocks review");
    await captureScreenshot("dialogue-notification-invalid-json.png");
    await set(composer + ' textarea[aria-label="Typed event payload (JSON)"]', '{"coins":1e999,"item":{"id":"shell"}}');
    assert.equal(await evalView(`document.querySelector(${JSON.stringify(composer + ' button[aria-label="Review notification"]')}).disabled`), true, "nonfinite JSON value blocks review");
    await set(composer + ' textarea[aria-label="Typed event payload (JSON)"]', '{"coins":4,"item":"pearl"}');
    assert.equal(await evalView(`document.querySelector(${JSON.stringify(composer + ' button[aria-label="Review notification"]')}).disabled`), true, "incorrect nested record blocks review");
    await set(composer + ' textarea[aria-label="Typed event payload (JSON)"]', '{"coins":4,"item":{"id":"pearl"},"tags":["one"]}');
    await click(composer + " .dialogue-payload-modes button:first-child");
    assert.equal(await evalView(`document.querySelector(${JSON.stringify(composer + ' input[aria-label="Payload item.id"]')}).value`), "pearl", "structured fields reflect JSON edits");
    assert.equal(await evalView(`document.querySelector(${JSON.stringify(composer + ' button[aria-label="Edit payload tags in JSON"]')}).textContent`), '["one"]', "complex values remain visible in fields mode");
    await reviewControl(/@emit revealed 0\.5 reward \[id:graph\.reward\.changed\] \{"coins":4,"item":\{"id":"pearl"\},"tags":\["one"\]\}/, composer + ' button[aria-label="Review notification"]');
    await showNotifications();
    await click(notificationRow + ' button[aria-label="Add notification to graph.hello"]');
    await set(composer + ' select[aria-label="Notification kind"]', "legacy");
    await set(composer + ' input[aria-label="Notification name"]', "sound.play");
    await set(composer + ' input[aria-label="Stable notification ID"]', "graph.bell");
    await set(composer + ' input[aria-label="Notification delay (seconds)"]', "0.1");
    await set(composer + ' textarea[aria-label="Legacy event payload"]', 'bell "low"');
    await reviewControl(/@event shown 0\.1 sound\.play \[id:graph\.bell\] "bell \\"low\\""/, composer + ' button[aria-label="Review notification"]');
    await showNotifications();
    await click(notificationRow + ' summary[aria-label="Actions for sound.play notification 2"]');
    await reviewControl(/@event shown 0\.1 sound\.play[\s\S]*@emit revealed 0\.5 reward/, notificationRow + ' button[aria-label="Move up sound.play notification 2"]');
    await showNotifications();
    await click(notificationRow + ' summary[aria-label="Actions for reward notification 2"]');
    await reviewControl(/@emit revealed 0\.5 reward[^\n]*\n@emit revealed 0\.5 reward/, notificationRow + ' button[aria-label="Duplicate reward notification 2"]', /@emit revealed 0\.5 reward/);
    const ids = [...document.getText().matchAll(/@emit revealed 0\.5 reward \[id:([^\]]+)\]/g)].map(match => match[1]);
    assert.equal(new Set(ids).size, 2, "duplicated notification gets a fresh ID");
    await showNotifications();
    await captureScreenshot("dialogue-notification-list.png");
    await click(notificationRow + ' summary[aria-label="Actions for reward notification 3"]');
    await requestReview('!document.getElementById("graph-proposal").hidden', notificationRow + ' button[aria-label="Remove reward notification 3"]');
    await click("#graph-apply");
    await waitFor(() => [...document.getText().matchAll(/@emit revealed 0\.5 reward/g)].length === 1, "duplicate notification removed");
    assert(document.getText().includes("[id:graph.reward.changed]"));
    assert(document.getText().includes("// @id graph.go\n-> Continue"));
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    for (let index = 0; index < 6; index++) await vscode.commands.executeCommand("undo");
    await waitFor(() => document.getText() === beforeControl, "undo notification additions, edits and ordering");
  } finally {
    webview.browser.dispose();
  }
  console.log("REAL_SERVER_DIALOGUE_CONTROL_AUTHORING step picker, typed actions and notifications, choice rules, editing and undo passed");
}

module.exports = { verifyDialogueControlAuthoring };
