"use strict";

const assert = require("node:assert/strict");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { waitFor } = require("../../webview/cdp");

async function verifyConsoleAccessibility(mainPath) {
  const document = await vscode.workspace.openTextDocument(mainPath);
  await vscode.window.showTextDocument(document, { preview: false });
  await vscode.commands.executeCommand("tua.console.open");
  let preview = await previewContext(process.env.TUA_REAL_SERVER_CDP_PORT, "Tua Game Console");
  const evaluate = async expression => preview.browser.evaluate(expression, await preview.browser.documentContext("Tua Game Console"));
  const wait = async (condition, label) => {
    try { return await waitFor(() => evaluate(condition), label, 20000); }
    catch (error) {
      console.error("Accessibility console state:", await evaluate('({ focus: document.activeElement?.id, width: innerWidth, rows: document.querySelectorAll(".row").length, active: document.getElementById("list").getAttribute("aria-activedescendant"), body: document.body.innerText })').catch(() => "unavailable"));
      throw error;
    }
  };
  const key = (id, value, options = {}) => evaluate(`document.getElementById(${JSON.stringify(id)}).dispatchEvent(new KeyboardEvent("keydown", ${JSON.stringify({ key: value, bubbles: true, cancelable: true, ...options })}))`);
  try {
    assert(await vscode.commands.executeCommand("tua.runLoveProject", {
      console: true, title: "Accessible console", instances: [{ name: "Game", args: ["peer"] }],
    }));
    await wait('[...document.querySelectorAll(".row")].some(row => row.textContent.includes("GAME_CONSOLE_READY"))', "game messages ready");
    await vscode.commands.executeCommand("workbench.action.toggleMaximizedPanel");
    await vscode.commands.executeCommand("tua.console.focus");
    await preview.browser.send("Emulation.setFocusEmulationEnabled", { enabled: true });
    await evaluate('document.getElementById("list").blur(); document.getElementById("list").focus()');
    await wait('document.getElementById("list").getAttribute("aria-activedescendant")', "initial keyboard focus");
    await key("list", "Home");
    await wait('document.getElementById(document.getElementById("list").getAttribute("aria-activedescendant"))?.getAttribute("aria-posinset") === "1"', "Home selects first result");
    await key("list", "End");
    await wait('(() => { const row = document.getElementById(document.getElementById("list").getAttribute("aria-activedescendant")); return row?.getAttribute("aria-posinset") === row?.getAttribute("aria-setsize"); })()', "End selects last result");
    const selected = await evaluate('document.getElementById("list").getAttribute("aria-activedescendant")');
    await key("list", " ");
    await wait('document.getElementById("detail").contains(document.activeElement)', "Space focuses details");
    await key(await evaluate("document.activeElement.id"), "Escape");
    await wait('document.getElementById("detail").hidden && document.activeElement.id === "list"', "Escape closes details and restores focus");
    assert.equal(await evaluate('document.getElementById("list").getAttribute("aria-activedescendant")'), selected);

    await key("list", "f", { ctrlKey: true });
    await wait('document.activeElement.id === "search"', "keyboard search shortcut");
    await evaluate('document.getElementById("search").value = "position.x"; document.getElementById("search").dispatchEvent(new Event("input"))');
    await wait('document.querySelectorAll(".row").length === 1 && document.getElementById("announcement").textContent.includes("1 message")', "filtered results announced");
    await evaluate('document.getElementById("list").focus()');
    await wait('document.querySelector(".row").getAttribute("aria-setsize") === "1"', "virtual list exposes total count");
    const context = await preview.browser.documentContext("Tua Game Console");
    const frameId = preview.browser.contexts.get(context)?.auxData?.frameId;
    const tree = await preview.browser.send("Accessibility.getFullAXTree", { frameId });
    assert(tree.nodes.some(node => node.role?.value === "listbox" && node.name?.value === "Game messages"));
    assert(tree.nodes.some(node => node.role?.value === "option" && node.name?.value?.includes("enemy.spawned")));
    assert(!await evaluate('document.querySelector(".row button")'), "no nested interactive listbox controls");
    await evaluate('document.querySelector(".row").click()');
    await wait('!document.getElementById("split").hidden && document.getElementById("split").clientWidth > 0', "wide resizable details");
    await evaluate('document.getElementById("split").focus()');
    await key("split", "End");
    await wait('Number(document.getElementById("split").getAttribute("aria-valuenow")) >= 64', "splitter announces max width");
    await key("split", "Home");
    await wait('Number(document.getElementById("split").getAttribute("aria-valuenow")) <= Number(document.getElementById("split").getAttribute("aria-valuemin")) + 1', "splitter announces min width");

    await vscode.commands.executeCommand("workbench.action.toggleMaximizedPanel");
    await vscode.commands.executeCommand("workbench.action.positionPanelRight");
    await vscode.commands.executeCommand("tua.console.open");
    preview.browser.dispose();
    preview = await previewContext(process.env.TUA_REAL_SERVER_CDP_PORT, "Tua Game Console");
    await wait('innerWidth <= 750 && document.querySelector(".row")', "narrow right panel");
    await evaluate('document.querySelector(".row").click()');
    await wait('!document.getElementById("detail").hidden && getComputedStyle(document.getElementById("split")).display === "none"', "narrow stacked detail layout");
    assert(await evaluate('document.getElementById("layout").scrollWidth <= document.getElementById("layout").clientWidth + 1'));
  } finally {
    await vscode.commands.executeCommand("workbench.action.positionPanelBottom");
    await vscode.commands.executeCommand("tua.stopLoveProject");
    preview.browser.dispose();
  }
  console.log("REAL_SERVER_GAME_CONSOLE_ACCESSIBILITY keyboard focus, search, accessibility tree, splitter and narrow panel passed");
}

module.exports = { verifyConsoleAccessibility };
