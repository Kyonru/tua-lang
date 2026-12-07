"use strict";
const { randomBytes } = require("node:crypto");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const vscode = require("vscode");
const { profileMetadata } = require("./metadata");

function escapeHtml(value) {
  return String(value ?? "").replace(/[&<>"']/gu, character => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[character]);
}

function millis(value) { return Number.isFinite(value) ? `${value.toFixed(2)} ms` : "—"; }

function renderStackTimeline(timeline) {
  if (!timeline) return "";
  const { boundaries, peak, rows } = timeline;
  const binCount = boundaries.length - 1;
  const seconds = ms => `${(ms / 1000).toFixed(3)} s`;
  const start = boundaries[0];
  const span = boundaries[binCount] - start;
  const tickCount = span === 0 ? 1 : Math.min(5, boundaries.length);
  const ticks = Array.from({ length: tickCount }, (_, index) => {
    const fraction = tickCount === 1 ? 0 : index / (tickCount - 1);
    return `<span style="--heat-tick:${fraction * 100}%">${seconds(start + span * fraction)}</span>`;
  }).join("");
  const stackRows = rows.map((row, index) => {
    const frame = row.stack.split("\n", 1)[0].replace(/^@/u, "");
    const label = row.location
      ? `${path.basename(row.location.sourcePath)}:${row.location.sourceLine}`
      : path.basename(frame) || "Unknown stack";
    const cells = [...row.counts].map(([bin, count], cellIndex) => {
      const interval = `${seconds(boundaries[bin])} – ${seconds(boundaries[bin + 1])}`;
      const value = `${interval} · ${count} ${count === 1 ? "sample" : "samples"}`;
      const intensity = Math.ceil(5 * count / peak);
      return `<button type="button" class="heat-cell heat-${intensity}" style="grid-column:${bin + 1}" tabindex="${cellIndex === 0 ? 0 : -1}" aria-pressed="false" data-time-samples="${value}" title="${value}" aria-label="${escapeHtml(label)}, ${value}"></button>`;
    }).join("");
    return `<div class="heat-row" data-stack="${escapeHtml(row.stack)}"${row.location ? ` data-timeline-source="${index}"` : ""}>
      <div class="heat-label"><span title="${escapeHtml(row.stack)}">${escapeHtml(label)}</span><b>${row.total}</b></div><div class="heat-bins">${cells}</div></div>`;
  }).join("");
  return `<section aria-labelledby="heat-title">
    <h3 id="heat-title">Stack sample timeline</h3>
    <p class="note">Time runs from left to right. Each row is one full stack, ranked by retained sample count. Stronger color means more samples. Select a cell to inspect the stack. Use the left and right arrow keys to move between sampled cells in a row.</p>
    <div class="heat-scroll" role="region" aria-label="Stack sample heatmap">
      <div class="heatmap" style="--heat-bins:${binCount}">
        <div class="heat-axis"><div class="heat-label"><span>Stack</span><b>Samples</b></div><div class="heat-ticks">${ticks}</div></div>
        ${stackRows}
      </div>
    </div>
    <p id="heat-selection" role="status"></p>
    <pre id="heat-stack" hidden></pre>
    <button type="button" id="heat-source" hidden>Open Tua source</button>
  </section>`;
}

const stackTimelineScript = `
function setHeatTabStop(cell) {
  const previous = cell.parentElement.querySelector('[tabindex="0"]');
  if (previous) previous.tabIndex = -1;
  cell.tabIndex = 0;
}
document.addEventListener('click', event => {
  const cell = event.target.closest('.heat-cell');
  if (!cell) return;
  const row = cell.closest('.heat-row');
  const selected = document.querySelector('.heat-cell[aria-pressed="true"]');
  if (selected) selected.setAttribute('aria-pressed', 'false');
  cell.setAttribute('aria-pressed', 'true');
  setHeatTabStop(cell);
  document.getElementById('heat-selection').textContent = cell.dataset.timeSamples;
  const stack = document.getElementById('heat-stack');
  stack.textContent = row.dataset.stack;
  stack.hidden = false;
  const source = document.getElementById('heat-source');
  source.hidden = row.dataset.timelineSource === undefined;
  source.dataset.index = row.dataset.timelineSource ?? '';
});
document.addEventListener('keydown', event => {
  const cell = event.target.closest('.heat-cell');
  if (!cell) return;
  const next = event.key === 'ArrowLeft' ? cell.previousElementSibling
    : event.key === 'ArrowRight' ? cell.nextElementSibling : null;
  if (!next) return;
  event.preventDefault();
  setHeatTabStop(next);
  next.focus();
});
const heatSource = document.getElementById('heat-source');
if (heatSource) heatSource.addEventListener('click', () => {
  if (!heatSource.hidden) vscode.postMessage({type: 'timelineSource', index: Number(heatSource.dataset.index)});
});
`;

function renderProfileHtml(model, nonce) {
  const metadata = profileMetadata(model.metadata);
  const jitLabel = enabled => enabled === null ? "unknown" : enabled ? "enabled" : "disabled";
  const context = `<p class="note">LÖVE ${escapeHtml(metadata.loveVersion)} · ${escapeHtml(metadata.luaJitVersion)} · ${escapeHtml(metadata.luaVersion)} · JIT ${jitLabel(metadata.jitEnabledStart)} at start / ${jitLabel(metadata.jitEnabledEnd)} at end. Target: ${escapeHtml(metadata.target)}. GC policy: ${escapeHtml(metadata.gcPolicy)}.</p><p class="note">Build: ${escapeHtml(metadata.buildIdentity)} · Revision: ${escapeHtml(metadata.revision)}. Capture mode: ${escapeHtml(metadata.mode)}; instrumentation affects timings. Lua memory is sampled heap size, not cumulative allocation. Net heap growth with GC running is not total allocated memory.</p>${metadata.benchmark ? `<p class="note">Benchmark: ${escapeHtml(metadata.benchmark.workload)} · ${metadata.benchmark.warmupUpdates ?? "unknown"} warm-up updates · ${metadata.benchmark.repetitions ?? "unknown"} repetitions · revision ${escapeHtml(metadata.benchmark.revision)}.</p>` : ""}`;

  const sampleRows = model.stacks.map((item, index) => {
    const location = item.location;
    const name = location ? `${location.sourcePath}:${location.sourceLine}` : item.stack.split("\n")[0];
    return `<tr><td><button type="button" data-source="${index}" ${location ? "" : "disabled"} aria-label="Open Tua source for sample ${index + 1}">${escapeHtml(name || "unknown frame")}</button>${location ? ` · <button type="button" data-generated="${index}" aria-label="Open generated Lua for sample ${index + 1}">Lua</button>` : ""}<small>${escapeHtml(item.stack.trim().split("\n").slice(0, 3).join(" ← "))}</small></td><td>${item.count}</td><td>${(item.share * 100).toFixed(1)}%</td></tr>`;
  }).join("");
  const frameRows = model.slowFrames.map(frame => `<tr><td>${frame.index}</td><td>${millis(frame.wallMs)}</td><td>${millis(frame.updateMs)}</td><td>${millis(frame.drawMs)}</td><td>${millis(frame.presentMs)}</td><td>${frame.wallMs > model.budgetMs ? "Over" : "Within"}</td><td>${Number.isFinite(frame.drawCalls) ? frame.drawCalls : "—"}</td><td>${Number.isFinite(frame.gcSamples) ? frame.gcSamples : "—"}</td><td>${Number.isFinite(frame.luaKb) ? (frame.luaKb / 1024).toFixed(1) : "—"}</td></tr>`).join("");
  const traceRows = model.traces.map((item, index) => `<tr><td>${escapeHtml(item.kind)}</td><td>${item.source ? `<button type="button" data-trace="${index}" aria-label="Open source for ${escapeHtml(item.name)}">${escapeHtml(item.name)}</button>` : escapeHtml(item.name)}</td><td>${item.calls}</td><td>${millis(item.totalMs)}</td><td>${millis(item.worstMs)}</td></tr>`).join("");
  const traceSection = model.traces.length || model.traceError ? `<section aria-labelledby="trace-title"><h2 id="trace-title">Selected game boundaries</h2><p class="note">Only categories selected at capture start are timed. These are exact wrapper durations, including nested work; totals can overlap.</p>${model.traceError ? `<p class="warning">Named tracing unavailable: ${escapeHtml(model.traceError)}</p>` : ""}${model.droppedTraces ? `<p class="warning">${model.droppedTraces} calls exceeded the 128-boundary limit.</p>` : ""}<div class="table-wrap"><table><thead><tr><th>Category</th><th>Boundary</th><th>Calls</th><th>Total</th><th>Worst</th></tr></thead><tbody>${traceRows || '<tr><td colspan="5">No selected boundaries ran.</td></tr>'}</tbody></table></div></section>` : "";
  const recentSection = model.errorMessage && model.recentTraces.length ? `<section aria-labelledby="recent-title"><h2 id="recent-title">Recent traced boundaries before failure</h2><p class="note">These are the last ${model.recentTraces.length} selected calls that completed; they are context, not a causal trace.</p><ol>${model.recentTraces.map(item => `<li>${escapeHtml(item.kind)} · ${escapeHtml(item.name)} · ${millis(item.elapsedMs)}</li>`).join("")}</ol></section>` : "";
  const inputSection = model.recordedInput ? `<section aria-labelledby="input-title"><h2 id="input-title">Recorded input</h2><p>${model.recordedInput.events.length} keyboard and mouse events retained.${model.recordedInput.dropped ? ` ${model.recordedInput.dropped} events were dropped; replay is unavailable.` : ""}</p>${model.recordedInput.dropped ? "" : '<button type="button" id="replay-input">Replay with current build</button>'}<p class="note">Replay uses frame order and the selected random seed. Time, external I/O, and game-managed seeds can change the result.</p></section>` : model.inputError ? `<p class="warning">Input capture unavailable: ${escapeHtml(model.inputError)}</p>` : "";
  const failure = model.errorMessage ? `<section aria-labelledby="failure-title"><h2 id="failure-title">Game failure</h2><p>${escapeHtml(model.errorMessage)}</p>${model.failureLocation ? '<button type="button" id="failure-source">Open Tua source</button>' : ""}</section>` : "";
  const cpuWindowWarning = model.droppedCpuCallbacks && model.cpuProfile ? `<p class="warning">${model.droppedCpuCallbacks} earlier CPU callbacks were evicted. The timelines show the retained window from ${millis(model.cpuProfile.startTime / 1000)} to ${millis(model.cpuProfile.endTime / 1000)}.</p>` : "";
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-${nonce}'"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Tua performance capture</title><style>
    body{font:var(--vscode-font-size) var(--vscode-font-family);color:var(--vscode-foreground);background:var(--vscode-editor-background);margin:0;padding:20px;line-height:1.5} main{max-width:1100px;margin:auto} h1{font-size:1.45rem;margin:0 0 8px} h2{font-size:1.1rem;margin:28px 0 8px} p{margin:8px 0} .summary{display:flex;flex-wrap:wrap;gap:18px;border-block:1px solid var(--vscode-panel-border);padding:14px 0;margin:16px 0}.summary div{min-width:115px}.summary strong{display:block;font-size:1.3rem;font-variant-numeric:tabular-nums}.summary span,small,.note{color:var(--vscode-descriptionForeground)} table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums} th,td{text-align:left;padding:7px 8px;border-bottom:1px solid var(--vscode-panel-border);vertical-align:top} th{position:sticky;top:0;background:var(--vscode-editor-background)} tr:hover{background:var(--vscode-list-hoverBackground)} button{font:inherit;color:var(--vscode-textLink-foreground);background:none;border:0;padding:0;text-align:left;cursor:pointer}button:hover{text-decoration:underline}button:disabled{color:var(--vscode-descriptionForeground);cursor:default}button:focus-visible{outline:2px solid var(--vscode-focusBorder);outline-offset:2px}small{display:block;max-width:70ch;overflow-wrap:anywhere} .table-wrap{overflow:auto;max-height:42vh} .warning{color:var(--vscode-editorWarning-foreground)}
    #heat-title{font-size:1rem;margin:16px 0 6px}
    .heat-scroll{border:1px solid var(--vscode-panel-border);max-height:40vh;overflow:auto}
    .heatmap{min-width:calc(13rem + var(--heat-bins) * 10px)}
    .heat-axis,.heat-row{display:grid;grid-template-columns:13rem minmax(0,1fr);align-items:stretch}
    .heat-axis{position:sticky;top:0;z-index:1;background:var(--vscode-editor-background)}
    .heat-row{min-height:24px;border-top:1px solid var(--vscode-panel-border)}
    .heat-label{display:flex;align-items:center;gap:8px;justify-content:space-between;padding:2px 8px;min-width:0}
    .heat-label span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
    .heat-label b,.heat-ticks{font-variant-numeric:tabular-nums;font-weight:normal;color:var(--vscode-descriptionForeground)}
    .heat-ticks{position:relative;min-height:1.6em;font-size:.85em}
    .heat-ticks span{position:absolute;top:50%;left:var(--heat-tick);transform:translate(-50%,-50%);white-space:nowrap}
    .heat-ticks span:first-child{padding-left:4px;transform:translateY(-50%)}
    .heat-ticks span:last-child:not(:first-child){padding-right:4px;transform:translate(-100%,-50%)}
    .heat-bins{display:grid;grid-template-columns:repeat(var(--heat-bins),minmax(0,1fr));background:linear-gradient(to right,var(--vscode-panel-border) 1px,transparent 1px) 0 0/calc(100% / var(--heat-bins)) 100%}
    .heat-cell{position:relative;min-width:0;min-height:22px}
    .heat-cell::before{content:'';position:absolute;inset:2px;background:var(--vscode-charts-blue,var(--vscode-textLink-foreground));opacity:var(--heat-level)}
    .heat-1{--heat-level:.25}.heat-2{--heat-level:.42}.heat-3{--heat-level:.61}.heat-4{--heat-level:.8}.heat-5{--heat-level:1}
    .heat-cell:focus-visible,.heat-cell[aria-pressed="true"]{outline:2px solid var(--vscode-focusBorder);outline-offset:-2px}
    #heat-stack{max-height:24vh;overflow:auto;white-space:pre-wrap;overflow-wrap:anywhere;padding:8px;background:var(--vscode-textCodeBlock-background)}
  </style></head><body><main><h1>LÖVE performance capture</h1>${context}<p class="note">${escapeHtml(model.reason)} · ${millis(model.durationMs)} captured. Frame wall time includes the game loop and any sleep; CPU rows and GC markers are statistical samples, not exact function durations.</p><div class="summary" aria-label="Capture summary"><div><strong>${millis(model.p50)}</strong><span>retained frame p50</span></div><div><strong>${millis(model.p95)}</strong><span>retained frame p95</span></div><div><strong>${millis(model.worst)}</strong><span>worst retained frame</span></div><div><strong>${model.sampleCount}</strong><span>CPU samples</span></div><div><strong>${model.missedBudget} / ${model.retainedFrames}</strong><span>over ${millis(model.budgetMs)} budget</span></div></div>${model.retainedFrames < model.frameCount ? `<p class="warning">Showing the latest ${model.retainedFrames} of ${model.frameCount} frames.</p>` : ""}${model.droppedSamples ? `<p class="warning">${model.droppedSamples} samples exceeded the 512-stack limit.</p>` : ""}${model.profileError ? `<p class="warning">CPU sampling unavailable: ${escapeHtml(model.profileError)}</p>` : ""}${inputSection}${failure}${recentSection}<section aria-labelledby="frames-title"><h2 id="frames-title">Slowest retained frames</h2><p class="note">Presentation is time spent in love.graphics.present(), including any wait inside that call. A present call inside a game callback appears in both columns.</p><div class="table-wrap"><table><thead><tr><th>Frame</th><th>Frame wall</th><th>Update callback</th><th>Draw callback</th><th>Presentation</th><th>Budget</th><th>Draw calls</th><th>GC samples</th><th>Lua heap MiB</th></tr></thead><tbody>${frameRows || '<tr><td colspan="9">No frames were captured.</td></tr>'}</tbody></table></div></section><section aria-labelledby="cpu-title"><h2 id="cpu-title">Sampled CPU stacks</h2><p class="note">Samples are sorted by their top stack path. Click a mapped location to open Tua source; LuaJIT inlining can make line attribution approximate.</p>${cpuWindowWarning}${renderStackTimeline(model.stackTimeline)}${model.cpuProfile ? '<p><button type="button" id="open-flame">Open flame chart</button> · <button type="button" id="export-cpu">Export .cpuprofile</button></p><p class="note">The flame chart uses recorded LuaJIT sample callbacks. Batched samples have no individual timestamps; this is an approximate CPU timeline.</p>' : '<p class="note">This capture has no timed CPU samples to export.</p>'}<div class="table-wrap"><table><thead><tr><th>Stack and source</th><th>Samples</th><th>Share</th></tr></thead><tbody>${sampleRows || '<tr><td colspan="3">No CPU samples were captured.</td></tr>'}</tbody></table></div></section>${traceSection}</main><script nonce="${nonce}">const vscode=acquireVsCodeApi();document.addEventListener('click',event=>{const button=event.target.closest('button[data-source]');if(button)vscode.postMessage({type:'source',index:Number(button.dataset.source)});else if(event.target.closest('button[data-trace]'))vscode.postMessage({type:'trace',index:Number(event.target.closest('button[data-trace]').dataset.trace)});else if(event.target.closest('button[data-generated]'))vscode.postMessage({type:'generated',index:Number(event.target.closest('button[data-generated]').dataset.generated)});else if(event.target.id==='open-flame')vscode.postMessage({type:'openFlame'});else if(event.target.id==='export-cpu')vscode.postMessage({type:'exportCpu'});else if(event.target.id==='replay-input')vscode.postMessage({type:'replay'});else if(event.target.id==='failure-source')vscode.postMessage({type:'failure'});});${stackTimelineScript}</script></body></html>`;
}

async function saveCpuProfile(model, target) {
  if (!model.cpuProfile) throw new Error("This capture has no timed CPU samples to export.");
  await fs.writeFile(target, `${JSON.stringify(model.cpuProfile)}\n`, "utf8");
}

async function exportCpuProfile(model) {
  if (!model?.cpuProfile) {
    await vscode.window.showInformationMessage("Profile a LÖVE game to capture timed CPU samples before exporting.");
    return;
  }
  try {
    const target = await vscode.window.showSaveDialog({ title: "Export LÖVE CPU profile", saveLabel: "Export .cpuprofile",
      filters: { "CPU profiles": ["cpuprofile"] } });
    if (target) {
      await saveCpuProfile(model, target.fsPath);
      await vscode.window.showInformationMessage(`CPU profile exported to ${target.fsPath}`);
    }
  } catch (error) {
    await vscode.window.showErrorMessage(`Could not export the CPU profile: ${error.message}`);
  }
}

function showProfile(model, onReplay) {
  const panel = vscode.window.createWebviewPanel("tuaProfile", "Tua Performance Capture", vscode.ViewColumn.Beside, { enableScripts: true });
  const nonce = randomBytes(16).toString("base64");
  panel.webview.html = renderProfileHtml(model, nonce);
  panel.webview.onDidReceiveMessage(async message => {
    if (message?.type === "replay" && onReplay) return onReplay();
    if (message?.type === "exportCpu") return exportCpuProfile(model);
    if (message?.type === "openFlame") {
      if (!model.cpuProfile) return;
      try {
        if (!vscode.extensions.getExtension("ms-vscode.vscode-js-profile-flame")) {
          const action = await vscode.window.showInformationMessage("Install Flame Chart Visualizer to open this CPU profile.", "Install extension");
          if (action === "Install extension") await vscode.commands.executeCommand("workbench.extensions.installExtension", "ms-vscode.vscode-js-profile-flame");
          return;
        }
        const directory = await fs.mkdtemp(path.join(os.tmpdir(), "tua-cpu-profile-"));
        const target = path.join(directory, "love.cpuprofile");
        await saveCpuProfile(model, target);
        await vscode.commands.executeCommand("vscode.openWith", vscode.Uri.file(target), "jsProfileVisualizer.cpuprofile.flame");
      } catch (error) { await vscode.window.showErrorMessage(`Could not open or export the CPU profile: ${error.message}`); }
      return;
    }
    let location;
    if (message?.type === "source" && Number.isSafeInteger(message.index)) location = model.stacks[message.index]?.location;
    if (message?.type === "timelineSource" && Number.isSafeInteger(message.index)) location = model.stackTimeline?.rows[message.index]?.location;
    if (message?.type === "failure") location = model.failureLocation;
    if (message?.type === "trace" && Number.isSafeInteger(message.index)) location = model.traces[message.index]?.source;
    if (message?.type === "generated" && Number.isSafeInteger(message.index)) {
      const sample = model.stacks[message.index]?.location;
      if (sample?.generatedPath && Number.isSafeInteger(sample.generatedLine)) {
        const document = await vscode.workspace.openTextDocument(vscode.Uri.file(sample.generatedPath));
        const line = Math.max(0, Math.min(document.lineCount - 1, sample.generatedLine - 1));
        await vscode.window.showTextDocument(document, { preview: true, selection: new vscode.Range(line, 0, line, 0) });
      }
      return;
    }
    if (!location?.sourcePath || !Number.isSafeInteger(location.sourceLine)) return;
    const document = await vscode.workspace.openTextDocument(vscode.Uri.file(location.sourcePath));
    const line = Math.max(0, Math.min(document.lineCount - 1, location.sourceLine - 1));
    await vscode.window.showTextDocument(document, { preview: true, selection: new vscode.Range(line, 0, line, 0) });
  });
  return panel;
}

module.exports = { exportCpuProfile, renderProfileHtml, saveCpuProfile, showProfile };
