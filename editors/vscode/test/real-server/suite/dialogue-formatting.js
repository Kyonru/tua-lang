"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueFormatting(mainPath) {
  const file = path.join(path.dirname(mainPath), "formatting.tdialogue");
  const source = "@dialogue 1\r\n@text rich\r\n[start]\r\n// @id formatting.greeting\r\n: 🐸 café (end)\r\n";
  fs.writeFileSync(file, source);
  const document = await vscode.workspace.openTextDocument(file);
  const editor = await vscode.window.showTextDocument(document, { preview: false });
  const start = document.positionAt(source.indexOf("café"));
  const end = start.translate(0, 4);
  const targets = await (await fetch(`http://127.0.0.1:${process.env.TUA_REAL_SERVER_CDP_PORT}/json/list`)).json();
  const page = targets.find(target => target.type === "page");
  assert(page, "native editor debugger target");
  const browser = await BrowserSession.connect(page.webSocketDebuggerUrl);
  const buttons = `[...document.querySelectorAll('.editor-actions .action-label')]
    .filter(element => /Emphasis|Italic|Underline|Strikethrough|Highlight|Whisper/.test(element.getAttribute('aria-label') || ''))`;
  const visible = `element => element.getClientRects().length > 0 && getComputedStyle(element).visibility !== 'hidden'`;
  const menuOpen = `[...document.querySelectorAll('.context-view .action-menu-item')].some(${visible})`;
  const menuButtons = `[...document.querySelectorAll('.context-view .action-menu-item .action-label')].filter(${visible})
    .filter(element => /Emphasis|Italic|Underline|Strikethrough|Highlight|Whisper/.test(element.getAttribute('aria-label') || ''))`;
  async function pointerClick(point) {
    await browser.send("Input.dispatchMouseEvent", { type: "mouseMoved", button: "none", ...point });
    await browser.send("Input.dispatchMouseEvent", { type: "mousePressed", button: "left", buttons: 1, clickCount: 1, ...point });
    await browser.send("Input.dispatchMouseEvent", { type: "mouseReleased", button: "left", buttons: 0, clickCount: 1, ...point });
  }
  async function openOverflow() {
    if (await browser.evaluate(menuOpen)) return true;
    const point = await browser.evaluate(`(() => {
      const button = document.querySelector('.editor-actions .codicon-toolbar-more');
      if (!button) return null;
      const rect = button.getBoundingClientRect();
      return {x:rect.left + rect.width/2, y:rect.top + rect.height/2};
    })()`);
    if (!point) return false;
    await pointerClick(point);
    await waitFor(() => browser.evaluate(menuOpen), "editor overflow menu");
    return true;
  }
  async function closeOverflow() {
    await browser.send("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    await browser.send("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    if (await browser.evaluate(menuOpen)) {
      // The active editor tab dismisses a context menu without moving the
      // text cursor, even when the host does not deliver Escape to the menu.
      const tab = await browser.evaluate(`(() => {
        const rect = document.querySelector('.editor-group-container.active .tab.active')?.getBoundingClientRect();
        return rect && {x: rect.left + rect.width/2, y: rect.top + rect.height/2};
      })()`);
      if (tab) await pointerClick(tab);
    }
    await waitFor(async () => !await browser.evaluate(menuOpen), "closed editor overflow menu");
  }
  const inspect = selector => browser.evaluate(`${selector}.map(element => ({
      label: element.getAttribute('aria-label'),
      disabled: element.getAttribute('aria-disabled') === 'true' || element.closest('.action-item').classList.contains('disabled'),
      active: (element.getAttribute('aria-label') || '').includes('(active)')
    }))`);
  async function state() {
    const visible = await inspect(buttons);
    if (visible.length === 6 || !await openOverflow()) return visible;
    try {
      return [...visible, ...await inspect(menuButtons)];
    } finally {
      await closeOverflow();
    }
  }
  async function ready(active = []) {
    await browser.focusActiveTextEditor();
    await waitFor(async () => {
      const items = await state();
      return items.length === 6 && items.every(item => !item.disabled &&
        item.active === active.some(name => item.label.includes(name)));
    }, `enabled icon toggles, pressed: ${active.join(', ')}`, 15000);
  }
  async function disabled() {
    await waitFor(async () => {
      const items = await state();
      return items.length === 6 && items.every(item => item.disabled && !item.active);
    }, "persistent disabled formatting icons", 10000);
  }
  async function click(name, expected) {
    const clicked = await browser.evaluate(`(() => { const button = ${buttons}.find(element => element.getAttribute('aria-label').includes(${JSON.stringify(name)})); button?.click(); return !!button; })()`);
    if (!clicked) {
      assert(await openOverflow(), `overflow available for ${name}`);
      const entry = (await inspect(menuButtons)).find(item => item.label.includes(name));
      assert(entry && !entry.disabled, `enabled overflow action ${name}`);
      await closeOverflow();
      // Verify the registered action through the real command service. The
      // menu itself is asserted separately because menu activation/focus
      // from synthetic CDP input varies across desktop hosts.
      const id = { Italic: "thought", Strikethrough: "strike" }[name] || name.toLowerCase();
      assert.equal(await vscode.commands.executeCommand(`tua.dialogue.format.${id}${entry.active ? ".active" : ""}`, document.uri), true);
    }
    await waitFor(() => document.getText() === source.replace("café", expected), `toggle ${name}`, 10000);
  }
  async function undoOrRedo(redo) {
    await browser.focusActiveTextEditor();
    await vscode.commands.executeCommand(redo ? "default:redo" : "default:undo");
  }
  try {
    await disabled();
    editor.selection = new vscode.Selection(end, start);
    await ready();
    await click("Emphasis", "[em]café[/em]");
    await ready(["Emphasis"]);
    await click("Italic", "[style=thought][em]café[/em][/style]");
    await ready(["Emphasis", "Italic"]);
    if (process.env.TUA_FORMATTING_SCREENSHOT) {
      const image = await browser.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(process.env.TUA_FORMATTING_SCREENSHOT, Buffer.from(image.data, "base64"));
    }
    await click("Emphasis", "[style=thought]café[/style]");
    await ready(["Italic"]);
    await undoOrRedo(false);
    await waitFor(
      () => document.getText() === source.replace("café", "[style=thought][em]café[/em][/style]"),
      "undo to restore the inner emphasis mark", 10000,
    );
    await undoOrRedo(true);
    await waitFor(
      () => document.getText() === source.replace("café", "[style=thought]café[/style]"),
      "redo to remove the inner emphasis mark again", 10000,
    );
    await ready(["Italic"]);
    await click("Highlight", "[style=highlight][style=thought]café[/style][/style]");
    await ready(["Italic", "Highlight"]);
    await click("Highlight", "[style=thought]café[/style]");
    await ready(["Italic"]);
    await click("Whisper", "[style=whisper][style=thought]café[/style][/style]");
    await ready(["Italic", "Whisper"]);
    await click("Whisper", "[style=thought]café[/style]");
    const beforeWrongUri = document.getText();
    assert.equal(await vscode.commands.executeCommand("tua.dialogue.format.emphasis", vscode.Uri.file(mainPath)), false);
    assert.equal(document.getText(), beforeWrongUri, "another editor's title action cannot edit this selection");
    editor.selections = [new vscode.Selection(start, end), new vscode.Selection(0, 0, 0, 3)];
    await disabled();
    assert.equal(await vscode.commands.executeCommand("tua.dialogue.format.emphasis"), false);
    editor.selection = new vscode.Selection(0, 0, 0, 5);
    await disabled();
    const hovers = await vscode.commands.executeCommand("vscode.executeHoverProvider", document.uri, start);
    assert(!hovers.flatMap(hover => hover.contents).some(item => item.value?.includes("Format dialogue")));
    await vscode.workspace.getConfiguration("tua.dialogue").update("formattingToolbar", false, vscode.ConfigurationTarget.Workspace);
    await waitFor(async () => (await state()).length === 0, "toolbar setting hides title actions");
    await vscode.workspace.getConfiguration("tua.dialogue").update("formattingToolbar", true, vscode.ConfigurationTarget.Workspace);
    await disabled();
    const currentStart = document.positionAt(document.getText().indexOf("café"));
    editor.selection = new vscode.Selection(currentStart, currentStart.translate(0, 4));
    await ready(["Italic"]);
    await editor.edit(builder => builder.delete(new vscode.Range(1, 0, 2, 0)));
    const plainSource = document.getText();
    assert.equal(await vscode.commands.executeCommand("tua.dialogue.format.emphasis"), false);
    assert.equal(document.getText(), plainSource, "cached actions cannot apply after removing rich mode");
    await disabled();
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
    console.log("REAL_SERVER_DIALOGUE_FORMATTING persistent icons, disabled/pressed states, independent toggles, undo/redo, wrong URI, multiple selections and toolbar setting passed");
  } catch (error) {
    error.message += `; document: ${document.getText()}; selection: ${JSON.stringify(editor.selection)}; visible toolbar state: ${JSON.stringify(await inspect(buttons))}`;
    throw error;
  } finally {
    browser.dispose();
  }
}

module.exports = { verifyDialogueFormatting };
