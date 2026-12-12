"use strict";

// Runs inside the actual VS Code extension test host, with the staged
// extension and server, never a test double. See M0's frozen UI suite.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { BrowserSession } = require("../../../editors/vscode/test/webview/cdp");
const { statsForValues, delay } = require("../../../editors/vscode/scripts/lsp-profile-common");

exports.run = async () => {
  const game = JSON.parse(process.env.TUA_VISIBLE_GAME);
  const out = process.env.TUA_VISIBLE_REPORT;
  const report = {
    scope: "VS Code command-trigger-to-DOM-visible measurement in real graphical editor; not physical pointer/keyboard latency. Poll every 10ms includes CDP/extension-host command scheduling. Warmup one per op, 20 measured cycles; offline local compiler profile, no model requests.",
    vscode: vscode.version,
    repeat: 20,
    completionNeedle: game.completion,
    hoverNeedle: game.hover,
    completion: [], hover: [], failures: [], transitionReadinessMs: {},
  };
  const persist = () => fs.writeFileSync(out, JSON.stringify(report, null, 2) + "\n");
  persist();
  let browser;
  let document;
  let editor;
  let source;
  async function wait(predicate, label, timeoutMs = 10_000) {
    const until = performance.now() + timeoutMs;
    while (performance.now() < until) {
      let timer;
      try {
        const result = await Promise.race([
          predicate(),
          new Promise((_, reject) => {
            timer = setTimeout(() => reject(new Error(`timeout waiting for ${label}`)),
              Math.max(1, until - performance.now()));
          }),
        ]);
        if (result) return;
      } finally {
        clearTimeout(timer);
      }
      await delay(10);
    }
    throw new Error(`timeout waiting for ${label}`);
  }

  function methodPosition(needle) {
    // M0 uses the first matching site. Relay Room has repeated session.get.
    const index = source.indexOf(needle);
    assert(index >= 0, `missing actual project needle: ${needle}`);
    return document.positionAt(index + needle.length);
  }

  async function screenshot(label) {
    const shot = await browser.send("Page.captureScreenshot", { format: "png" });
    fs.writeFileSync(path.join(path.dirname(out), `${label}.png`), Buffer.from(shot.data, "base64"));
  }

  try {
    const extension = vscode.extensions.getExtension(process.env.TUA_VISIBLE_EXTENSION_ID);
    assert(extension, "staged extension missing");
    await extension.activate();
    const [workspace] = vscode.workspace.workspaceFolders;
    const uri = vscode.Uri.joinPath(workspace.uri, "src", game.file);
    document = await vscode.workspace.openTextDocument(uri);
    editor = await vscode.window.showTextDocument(document, { preview: false });
    source = document.getText();
    const targets = await (await fetch(`http://127.0.0.1:${process.env.TUA_VISIBLE_CDP_PORT}/json/list`)).json();
    const target = targets.find((item) => item.type === "page");
    assert(target, "test instance has no graphical page");
    browser = await BrowserSession.connect(target.webSocketDebuggerUrl);
    const member = JSON.stringify(game.completionLabel);
    const hoverOffset = source.indexOf(game.hover) + game.hover.length;
    const hoverWord = JSON.stringify(game.hover.split(".").at(-1) +
      (source.slice(hoverOffset).match(/^[A-Za-z0-9_]*/)?.[0] || ""));
    const suggest = () => browser.evaluate(`(() => {
      const el = document.querySelector('.suggest-widget');
      return !!el && el.classList.contains('visible') && getComputedStyle(el).display !== 'none' &&
        el.textContent.includes(${member});
    })()`);
    const hover = () => browser.evaluate(`(() => [...document.querySelectorAll('.monaco-hover')]
      .some(el => el.getClientRects().length > 0 && el.innerText.includes(${hoverWord})))()`);

    await browser.send("Page.bringToFront");
    await vscode.commands.executeCommand("workbench.action.focusActiveEditorGroup");
    await wait(() => browser.evaluate("!!document.querySelector('.monaco-editor.focused .native-edit-context')"),
      "focused Monaco edit context");
    await browser.evaluate("document.querySelector('.monaco-editor.focused .native-edit-context').focus()");
    // Verify actual editor providers in the real host before viewing their
    // visible widgets. Provider completion time is NOT a visible timing.
    await wait(async () => {
      const result = await vscode.commands.executeCommand("vscode.executeCompletionItemProvider",
        uri, methodPosition(game.completion));
      return result?.items?.some((item) =>
        (typeof item.label === "string" ? item.label : item.label.label) === game.completionLabel);
    }, "Tua member completion readiness", 60_000);
    await wait(async () => {
      const result = await vscode.commands.executeCommand("vscode.executeHoverProvider",
        uri, methodPosition(game.hover));
      return result?.length > 0;
    }, "Tua hover provider readiness", 60_000);

    for (const [label, needle, trigger, hide, visible] of [
      ["completion", game.completion, "editor.action.triggerSuggest", "hideSuggestWidget", suggest],
      ["hover", game.hover, "editor.action.showHover", "editor.action.hideHover", hover],
    ]) {
      if (label === "completion") {
        const start = methodPosition(game.completion);
        const end = document.lineAt(start.line).range.end;
        assert(await editor.edit((builder) => builder.delete(new vscode.Range(start, end))));
      } else {
        assert(await editor.edit((builder) => builder.replace(
          new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)), source)));
      }
      const position = methodPosition(needle);
      // editor.edit resolves before the language server has necessarily
      // consumed the new document revision. Warm the *actual overlay*
      // provider, not the prior buffer. Especially after restoring the
      // full hover token, a result at that token proves the new source was
      // observed. This preparation is reported separately from widget time.
      if (label === "hover") {
        try { await vscode.commands.executeCommand("hideSuggestWidget"); } catch {}
      }
      const readinessStart = performance.now();
      await wait(async () => {
        if (label === "completion") {
          const result = await vscode.commands.executeCommand("vscode.executeCompletionItemProvider", uri, position);
          return result?.items?.some((item) =>
            (typeof item.label === "string" ? item.label : item.label.label) === game.completionLabel);
        }
        const result = await vscode.commands.executeCommand("vscode.executeHoverProvider", uri, position);
        return result?.length > 0;
      }, `${label} provider readiness after source transition`, 60_000);
      report.transitionReadinessMs[label] = performance.now() - readinessStart;
      persist();
      editor.selection = new vscode.Selection(position, position);
      editor.revealRange(new vscode.Range(position, position));
      await vscode.commands.executeCommand("workbench.action.focusActiveEditorGroup");
      await browser.evaluate("document.querySelector('.monaco-editor.focused .native-edit-context')?.focus()");
      for (let sample = -1; sample < report.repeat; sample++) {
        try { await vscode.commands.executeCommand(hide); } catch {}
        if (await visible()) {
          editor.selection = new vscode.Selection(position.translate(1, 0), position.translate(1, 0));
          await delay(30);
          editor.selection = new vscode.Selection(position, position);
        }
        await wait(async () => !(await visible()), `closed ${label} widget`);
        await delay(75);
        const start = performance.now();
        const command = vscode.commands.executeCommand(trigger);
        await wait(visible, `${label} widget`);
        const ms = performance.now() - start;
        await command;
        if (sample >= 0) {
          report[label].push(ms);
          persist();
        }
      }
      report[label + "Stats"] = statsForValues(report[label]);
      await screenshot(label);
      persist();
    }
  } catch (error) {
    report.failures.push(error.message);
    if (browser) {
      report.failedWidget = await browser.evaluate("document.querySelector('.suggest-widget')?.outerHTML?.slice(0,4000) || ''");
      await screenshot("failure");
    }
    throw error;
  } finally {
    browser?.dispose();
    persist();
  }
};
