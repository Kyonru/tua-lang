"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");

// Exercise the actual palette, draft editor, connection menu and reparsed
// source cards. Keep the expected output names independent of the server.
module.exports = async function exerciseColors(view, wave, original) {
  const { browser, frames } = await require("./shader-wiring").pointerTools(view);
  try {
    await checkColors(view, wave, original, browser, frames);
  } finally {
    browser.dispose();
  }
};

async function checkColors(view, wave, original, browser, frames) {
  const inventory = await fs.readFile(path.resolve(__dirname, "../../shader-graph-inventory.csv"), "utf8");
  const rows = inventory.split(/\r?\n/).filter(line => /^[^,]+,M6,A,/.test(line));
  assert.equal(rows.length, 26);
  const initial = original.toString();
  const run = (fn, ...args) => view.evaluate("(" + fn + ")(..." + JSON.stringify(args) + ")");
  const idle = () => run(() => !document.querySelector(".draft, .node[data-family=Color], .node[data-family=Composite]")
    && !!document.querySelector(".node[data-label='0.01']") && !document.querySelector("#status").textContent.includes("Updating"));
  let count = 0;
  for (const row of rows) {
    const [id, , , , , title] = row.split(",");
    const key = id[0].toLowerCase() + id.slice(1);
    const ports = [...row.split(" | Out ")[1].matchAll(/(?:^|, )([^",]+) · (float|vec4)/g)];
    assert(ports.length, id);
    for (const [index, [, label, type]] of ports.entries()) {
      await waitFor(idle, title + " restored wave");
      await run(() => document.querySelector("#show-palette").click());
      await waitFor(() => run(key => {
        const row = document.querySelector('#palette-items [data-item="' + key + '"]');
        if (!row || row.disabled) return false;
        row.click();
        document.querySelector("#close-palette").click();
        return true;
      }, key), title + " palette row");
      await waitFor(() => run(title => document.querySelector(".draft strong")?.textContent === title, title), title + " draft");
      const edited = await run(() => {
        const field = document.querySelector(".draft .scalar");
        if (!field) return false;
        field.focus();
        field.value = "0.375";
        field.dispatchEvent(new KeyboardEvent("keydown", {key: "Enter", bubbles: true}));
        return true;
      });
      if (edited) await waitFor(() => run(() => document.querySelector(".draft .scalar")?.value === "0.375"), title + " draft value");
      assert.equal(wave.getText(), initial);
      const choice = await run((index, type) => {
        const socket = document.querySelectorAll(".draft .source")[index];
        socket.focus();
        socket.dispatchEvent(new KeyboardEvent("keydown", {key: "Enter", bubbles: true}));
        const options = [...document.querySelectorAll("#wire-menu[open] section button")];
        const destination = type === "float" ? "Connect · Sine" : "Connect · Fragment Output";
        const row = options.find(button => button.textContent.startsWith(destination));
        if (!row) return options.slice(0, 8).map(button => button.textContent);
        row.click();
        return socket.getAttribute("aria-label");
      }, index, type);
      assert.equal(choice, label + " · output · " + type, title);
      await waitFor(() => wave.getText().includes("tua" + id + "("), title + " · " + label);
      await waitFor(() => run((title, edited, count) => {
        const card = [...document.querySelectorAll(".node:not(.draft)")].find(n => n.querySelector("strong")?.textContent === title);
        return card && card.querySelectorAll(".source.connectable").length === count
          && (!edited || card.querySelector(".scalar")?.value === "0.375");
      }, title, edited, ports.length), title + " reopened typed ports");
      const layout = await run(title => {
        const nodes = [...document.querySelectorAll(".node")];
        const card = nodes.find(n => n.querySelector("strong")?.textContent === title);
        const parts = [...card.querySelectorAll(".port")].map(el => el.getBoundingClientRect());
        const collisions = [...card.querySelectorAll(".out")].filter(el => {
          const range = document.createRange();
          range.selectNodeContents(el);
          const box = range.getBoundingClientRect();
          return parts.some(p => p.bottom > box.top && p.top < box.bottom && p.right > box.left);
        });
        return { collisions: collisions.map(el => el.textContent),
          storage: nodes.filter(n => /^(vec4|float) tuaWire\d+;$/.test(n.dataset.label)).length };
      }, title);
      assert.deepEqual(layout, { collisions: [], storage: 0 }, title);
      assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
      await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
      await vscode.commands.executeCommand("workbench.action.focusFirstEditorGroup");
      await waitFor(() => vscode.window.activeTextEditor?.document === wave, "wave has focus");
      await waitFor(() => browser.evaluate('!!document.activeElement?.closest(".monaco-editor")'), "text editor keyboard focus");
      await frames();
      await vscode.commands.executeCommand("undo");
      await waitFor(() => wave.getText() === initial, title + " single undo");
      count++;
      await frames();
    }
  }
  assert.equal(count, 41);
  await waitFor(idle, "wave after colors");
  if (await run(() => !document.querySelector("#inspector").hidden)) await run(() => document.querySelector("#details").click());
  console.log("SHADER_GRAPH_M6A passed 26 palette nodes, 41 output connections, editable defaults, reparse and undo");
}
