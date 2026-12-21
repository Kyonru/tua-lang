"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { waitFor } = require("../../webview/cdp");

function summarize(samples) {
  const sorted = [...samples].sort((a, b) => a - b);
  return { medianMs: sorted[Math.ceil(sorted.length / 2) - 1], p95Ms: sorted[Math.ceil(sorted.length * 0.95) - 1] };
}

async function verifyConsoleBenchmark(mainPath) {
  const trigger = path.join(path.dirname(path.dirname(mainPath)), "benchmark-trigger.txt");
  fs.writeFileSync(trigger, "");
  const document = await vscode.workspace.openTextDocument(mainPath);
  await vscode.window.showTextDocument(document, { preview: false });
  await vscode.commands.executeCommand("tua.console.open");
  const preview = await previewContext(process.env.TUA_REAL_SERVER_CDP_PORT, "Tua Game Console");
  const evaluate = async expression => preview.browser.evaluate(expression, await preview.browser.documentContext("Tua Game Console"));
  const wait = async (expression, label) => {
    try {
      return await waitFor(() => evaluate(expression), label, 25000);
    } catch (error) {
      console.error("Benchmark console state:", await evaluate("document.body.innerText").catch(() => "unavailable"));
      throw error;
    }
  };
  const visible = (marker) => `Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes(${JSON.stringify(marker)}))`;
  try {
    assert(await vscode.commands.executeCommand("tua.runLoveProject", {
      console: true, title: "Console benchmark", instances: [{ name: "Player", args: [trigger] }],
    }));
    await wait(visible("BENCH_READY"), "benchmark game ready");
    await evaluate(`(() => {
      const session = document.getElementById("session");
      session.value = [...session.options].find(option => option.textContent.includes("Console benchmark: Player")).value;
      session.dispatchEvent(new Event("change"));
    })()`);
    await wait(visible("BENCH_READY"), "player selected");

    const before = process.memoryUsage();
    const burst = [];
    for (let index = 0; index <= 10; index++) {
      const marker = "BENCH_END_" + index;
      // The end marker is unique even when several bursts are still retained.
      const condition = visible(marker);
      await evaluate(`(() => {
        const start = performance.now();
        window.benchmarkPaint = new Promise(resolve => {
          const observer = new MutationObserver(check);
          observer.observe(document.getElementById("rows"), { childList: true, subtree: true });
          function check() {
            if (!(${condition})) return;
            observer.disconnect();
            requestAnimationFrame(() => requestAnimationFrame(() => resolve(performance.now() - start)));
          }
          check();
        });
        return true;
      })()`);
      fs.writeFileSync(trigger, String(index));
      const elapsed = await evaluate("window.benchmarkPaint");
      if (index) burst.push(elapsed);
    }
    const after = process.memoryUsage();
    const status = await evaluate('document.getElementById("status").textContent');
    assert.match(status, /older messages evicted/);
    const typing = [];
    const filter = [];
    const scrolling = [];
    for (let sample = 0; sample < 5; sample++) {
      const inputLatency = await evaluate(`new Promise(resolve => {
        const start = performance.now();
        const field = document.getElementById("search");
        field.value = "bench.target";
        field.dispatchEvent(new Event("input"));
        requestAnimationFrame(() => requestAnimationFrame(() => resolve(performance.now() - start)));
      })`);
      typing.push(inputLatency);
      const filterStart = Date.now();
      await wait('document.querySelectorAll(".row").length > 0 && [...document.querySelectorAll(".row")].every(row => row.textContent.includes("bench.target"))', "filtered visible rows");
      filter.push(Date.now() - filterStart + inputLatency);
      await evaluate('document.getElementById("search").value = ""; document.getElementById("search").dispatchEvent(new Event("input"))');
      await wait(visible("duplicate update"), "unfiltered rows");
      const scroll = await evaluate(`new Promise(resolve => {
        const start = performance.now();
        const list = document.getElementById("list");
        const previous = document.querySelector(".row")?.id;
        list.scrollTop = list.scrollTop > 0 ? 0 : list.scrollHeight;
        requestAnimationFrame(() => requestAnimationFrame(() => resolve({
          elapsed: performance.now() - start,
          changed: document.querySelector(".row")?.id !== previous
        })));
      })`);
      assert(scroll.changed, "scroll changes the virtualized row range");
      scrolling.push(scroll.elapsed);
    }
    const renderedRows = await evaluate('document.querySelectorAll(".row").length');
    assert(renderedRows < 100, "large retained sessions render a bounded visible range");
    console.log("REAL_SERVER_GAME_CONSOLE_BENCHMARK", JSON.stringify({
      recordsSent: 11011, status, burst: summarize(burst), typing: summarize(typing),
      filter: summarize(filter), scrolling: summarize(scrolling),
      extensionHostHeapDelta: after.heapUsed - before.heapUsed,
      extensionHostRssDelta: after.rss - before.rss,
      renderedRows,
      rendererHeap: await preview.browser.send("Runtime.getHeapUsage").catch(() => null),
    }));
  } finally {
    await vscode.commands.executeCommand("tua.stopLoveProject");
    preview.browser.dispose();
  }
}

module.exports = { verifyConsoleBenchmark };
