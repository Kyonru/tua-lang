"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const textHistory = require("./text-history");

// Exercise the actual palette, draft editor, connection menu and reparsed
// source cards. Keep the expected output names independent of the server.
module.exports = async function exerciseColors(view, wave, original) {
  const { browser, frames } = await require("./shader-wiring").pointerTools(view);
  try {
    // Undo updates the editor before the server publishes the replacement
    // graph. Track snapshot versions so the next palette click cannot address
    // a stale graph while the document is already back at its original text.
    await view.evaluate(`(() => {
      window.tuaTestShaderSnapshotVersion = ${wave.version};
      window.addEventListener("message", event => {
        if (event.data?.type === "snapshot") window.tuaTestShaderSnapshotVersion = event.data.documentVersion;
      });
    })()`);
    await checkOperations(view, wave, original, browser, frames, "A", 26, 41);
    await checkOperations(view, wave, original, browser, frames, "B", 28, 39);
    await checkOperations(view, wave, original, browser, frames, "C", 23, 27);
    await checkOperations(view, wave, original, browser, frames, "D", 15, 17);
    await checkOperations(view, wave, original, browser, frames, "E", 16, 20);
  } finally {
    browser.dispose();
  }
};

async function checkOperations(view, wave, original, browser, frames, batch, nodeCount, outputs) {
  const inventory = await fs.readFile(path.resolve(__dirname, "../../shader-graph-inventory.csv"), "utf8");
  const rows = inventory.split(/\r?\n/).filter(line => line.split(",").slice(1, 3).join(",") === "M6," + batch);
  assert.equal(rows.length, nodeCount);
  const initial = original.toString();
  const run = (fn, ...args) => view.evaluate("(" + fn + ")(..." + JSON.stringify(args) + ")");
  const idle = () => run(version => window.tuaTestShaderSnapshotVersion === version &&
    !document.querySelector(".draft, .node[data-family=Color], .node[data-family=Composite], .node[data-family=UV], .node[data-family='Fake 3D']")
    && !!document.querySelector(".node[data-label='0.01']") && !document.querySelector("#status").textContent.includes("Updating"), wave.version);
  let count = 0;
  for (const row of rows) {
    const [id, , , , , title, family] = row.split(",");
    const key = id[0].toLowerCase() + id.slice(1);
    const ports = [...row.split(" | Out ")[1].matchAll(/(?:^|, )([^",]+) · (float|vec[234])/g)];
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
        const field = document.querySelector(".draft .scalar") || document.querySelector(".draft .vector-field");
        if (!field) return null;
        const vector = field.classList.contains("vector-field");
        const width = vector ? Number(field.closest(".port").dataset.glsl.at(-1)) : 1;
        const lanes = ["0.375", ...Array(width - 1).fill("0")];
        field.focus();
        field.value = lanes.join(", ");
        field.dispatchEvent(new KeyboardEvent("keydown", {key: "Enter", bubbles: true}));
        return { vector, value: lanes.join(" "), source: "0.375" + ", 0.0".repeat(width - 1) };
      });
      if (row.split(" | Out ")[0].split("In ").at(-1).includes(" · float")) {
        assert(edited && !edited.vector, title + " should expose a scalar field");
      } else if (key === "simpleNoise") {
        assert.equal(edited, null, "Simple Noise binds the pixel UV without a numeric default");
      } else if (["C", "D", "E"].includes(batch)) {
        assert(edited?.vector, title + " should expose a vector field");
      }
      if (edited) await waitFor(() => run(({ vector, value }) =>
        document.querySelector(vector ? ".draft .vector-field" : ".draft .scalar")?.value === value, edited), title + " draft value");
      assert.equal(wave.getText(), initial);
      const choice = await run((index, type) => {
        const socket = document.querySelectorAll(".draft .source")[index];
        socket.focus();
        socket.dispatchEvent(new KeyboardEvent("keydown", {key: "Enter", bubbles: true}));
        const options = [...document.querySelectorAll("#wire-menu[open] section button")];
        const destination = { float: "Connect · Sine", vec2: "Connect · Texel",
          vec3: "Combine · Fragment Output", vec4: "Connect · Fragment Output" }[type];
        const row = options.find(button => button.textContent.startsWith(destination)
          && (type !== "vec2" || button.textContent.endsWith(" · UV")));
        if (!row) return options.slice(0, 8).map(button => button.textContent);
        row.click();
        return socket.getAttribute("aria-label");
      }, index, type);
      assert.equal(choice, label + " · output · " + type, title);
      if (type === "vec3") {
        await waitFor(() => run(() => document.querySelector("#wire-menu[open] pre:last-of-type")?.textContent.includes("vec4(")),
          title + " preview vec3 to color");
        await run(() => document.querySelector("#wire-menu > button:last-of-type").click());
      }
      await waitFor(() => wave.getText().includes("tua" + id + "("), title + " · " + label);
      if (edited) assert(wave.getText().includes(edited.source), title + " inserted value");
      await waitFor(() => run((title, edited, count, family) => {
        const card = [...document.querySelectorAll(".node:not(.draft)")].find(n => n.querySelector("strong")?.textContent === title);
        return card?.dataset.family === family && card.querySelectorAll(".source.connectable").length === count
          && (!edited || edited.vector || card.querySelector(".scalar")?.value === "0.375");
      }, title, edited, ports.length === 1 ? ({ vec2: 3, vec3: 4, vec4: 6 }[type] || 1) : ports.length, family),
      title + " reopened typed ports");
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
          storage: nodes.filter(n => /^(vec[234]|float) tuaWire\d+;$/.test(n.dataset.label)).length };
      }, title);
      assert.deepEqual(layout, { collisions: [], storage: 0 }, title);
      assert.deepEqual(await fs.readFile(wave.uri.fsPath), original);
      await textHistory(wave);
      await waitFor(() => wave.getText() === initial, title + " single undo");
      count++;
      await frames();
    }
  }
  assert.equal(count, outputs);
  await waitFor(idle, "wave after M6" + batch);
  if (await run(() => !document.querySelector("#inspector").hidden)) await run(() => document.querySelector("#details").click());
  console.log("SHADER_GRAPH_M6" + batch, "passed", nodeCount, "palette nodes,", count,
    "output connections, editable defaults, reparse and undo");
}
