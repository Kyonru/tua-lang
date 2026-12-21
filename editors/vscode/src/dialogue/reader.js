"use strict";

// Serialized into the webview. This navigates compiler-authored sections only;
// it never evaluates dialogue expressions or executes runtime effects.
function installReader(uri, labels, appliedMock, hasMock, initialView = "flow", initialSection = "", defaultMock = "") {
  const input = document.getElementById("mock-context");
  const mockStatus = document.getElementById("mock-status");
  const mockControls = input.closest(".mock-controls");
  const savedMock = vscode.getState()?.dialogueMockEditor;
  if (!mockControls.open && savedMock?.uri === uri) mockControls.open = savedMock.open;
  mockControls.addEventListener("toggle", () => vscode.setState({ ...vscode.getState(), dialogueMockEditor: { uri, open: mockControls.open } }));
  const updateMockStatus = () => {
    mockStatus.textContent = appliedMock !== null && input.value !== appliedMock
      ? "Unapplied changes" : hasMock ? "Applied mock context" : "Authored view";
    if (appliedMock === null && input.value.trim() !== defaultMock.trim()) {
      mockStatus.textContent = "Unapplied draft · authored view";
    }
  };
  input.addEventListener("input", updateMockStatus);
  updateMockStatus();
  if (!labels.length || !document.getElementById("dialogue-panel")) return;

  const saved = vscode.getState()?.dialogueReader;
  const signature = JSON.stringify(labels);
  const validIndex = value => Number.isInteger(value) && value >= 0 && value < labels.length;
  const sameDocument = saved?.uri === uri;
  const restored = sameDocument && saved.signature === signature;
  let history = restored && Array.isArray(saved.history) ? saved.history.filter(validIndex).slice(-100) : [0];
  if (!history.length) history = [0];
  const pendingSection = vscode.getState()?.dialoguePendingSection;
  if (pendingSection?.uri === uri) {
    const index = labels.indexOf(pendingSection.label);
    if (validIndex(index)) history = [index];
    vscode.setState({ ...vscode.getState(), dialoguePendingSection: undefined });
  }
  if (initialSection) {
    const entry = labels.indexOf(initialSection);
    if (validIndex(entry)) history = [entry];
  }
  let mode = initialSection ? "split" : sameDocument && ["split", "graph", "dialogue"].includes(saved.workspaceMode)
    ? saved.workspaceMode : (sameDocument ? saved.view === "read" : initialView === "read") ? "dialogue" : "split";
  const boundedWidth = value => Math.max(28, Math.min(70, value));
  let panelWidth = sameDocument && Number.isFinite(saved.panelWidth) ? boundedWidth(saved.panelWidth) : 42;
  const layout = document.querySelector(".reader-layout");
  const toolbar = document.querySelector(".reader-toolbar");
  const panel = document.getElementById("dialogue-panel");
  const flowPane = document.getElementById("flow-pane");
  const splitter = document.getElementById("dialogue-splitter");
  const expand = document.getElementById("expand-dialogue");
  const wideSplit = window.matchMedia("(min-width: 951px)");
  const outlineToggle = document.getElementById("toggle-outline");
  const wideReader = window.matchMedia("(min-width: 651px)");
  let wideOutlinePreference = sameDocument && typeof saved.outlineOpen === "boolean" ? saved.outlineOpen : undefined;
  let narrowOutlinePreference = sameDocument && typeof saved.narrowOutlineOpen === "boolean" ? saved.narrowOutlineOpen : undefined;
  const outlineIsOpen = () => wideReader.matches ? wideOutlinePreference ?? (mode === "dialogue") : narrowOutlinePreference ?? false;
  const picker = document.getElementById("section-picker");
  const inspector = document.getElementById("flow-reader");
  const filter = document.getElementById("section-filter");
  const sectionButtons = [...document.querySelectorAll(".section-list [data-select-section]")];
  const map = document.querySelector(".dialogue-map");
  const mappedSectionCount = Number(map?.dataset.sectionCount || 0);
  const mockPanel = document.querySelector(".mock-controls");
  if (sameDocument && saved.mockOpen) mockPanel.open = true;
  const save = () => vscode.setState({ ...vscode.getState(), dialogueReader: {
    uri, signature, history, workspaceMode: mode, panelWidth, outlineOpen: wideOutlinePreference, narrowOutlineOpen: narrowOutlinePreference, mockOpen: mockPanel.open, filter: filter.value,
  } });
  mockPanel.addEventListener("toggle", save);
  function filterSections() {
    const query = filter.value.trim().toLocaleLowerCase();
    let count = 0;
    for (const button of sectionButtons) {
      button.hidden = !button.dataset.label.toLocaleLowerCase().includes(query);
      if (!button.hidden) count++;
    }
    document.getElementById("section-filter-count").textContent = query ? count + " / " + sectionButtons.length : String(sectionButtons.length);
    document.getElementById("section-filter-empty").hidden = count > 0;
  }
  filter.value = sameDocument && typeof saved.filter === "string" ? saved.filter : "";
  filterSections();
  filter.addEventListener("input", () => { filterSections(); save(); });

  function updatePanelWidth(value) {
    panelWidth = boundedWidth(value);
    layout.style.setProperty("--dialogue-panel-width", panelWidth + "%");
    splitter.setAttribute("aria-valuenow", String(Math.round(panelWidth)));
  }
  function renderLayout() {
    const panelOpen = mode !== "graph";
    const graphOpen = mode !== "dialogue";
    panel.hidden = !panelOpen;
    flowPane.hidden = !graphOpen;
    splitter.hidden = mode !== "split" || !wideSplit.matches;
    layout.classList.toggle("map-only", !panelOpen);
    layout.classList.toggle("dialogue-only", !graphOpen);
    inspector.setAttribute("aria-pressed", String(panelOpen));
    expand.setAttribute("aria-pressed", String(!graphOpen));
    expand.textContent = graphOpen ? "Expand" : "Restore split";
    expand.title = graphOpen ? "Expand dialogue panel" : "Restore graph and dialogue";
    const outlineOpen = outlineIsOpen();
    layout.classList.toggle("outline-closed", !outlineOpen);
    toolbar.classList.toggle("outline-closed", !outlineOpen);
    outlineToggle.setAttribute("aria-expanded", String(outlineOpen && panelOpen));
    if (map) map.open = graphOpen;
    updatePanelWidth(panelWidth);
    document.dispatchEvent(new CustomEvent("dialogue-panel-visibility", { detail: panelOpen }));
  }
  function locateAfterResize() {
    if (mode !== "dialogue") document.dispatchEvent(new Event("dialogue-recenter"));
  }
  function setMode(next, scroll = false) {
    const changed = mode !== next;
    mode = next;
    renderLayout();
    save();
    if (changed) {
      document.dispatchEvent(new Event("dialogue-layout-changed"));
      locateAfterResize();
    }
    if (scroll && !wideSplit.matches && mode !== "graph") panel.scrollIntoView({ block: "start" });
  }
  let resize;
  splitter.addEventListener("pointerdown", event => {
    if (event.button !== 0) return;
    splitter.setPointerCapture(event.pointerId);
    resize = { x: event.clientX, width: layout.clientWidth, initial: panelWidth };
    layout.classList.add("resizing-dialogue");
    event.preventDefault();
  });
  splitter.addEventListener("pointermove", event => {
    if (resize && resize.width) updatePanelWidth(resize.initial - (event.clientX - resize.x) * 100 / resize.width);
  });
  function finishResize() {
    if (!resize) return;
    resize = undefined;
    layout.classList.remove("resizing-dialogue");
    save();
    locateAfterResize();
  }
  splitter.addEventListener("pointerup", finishResize);
  splitter.addEventListener("lostpointercapture", finishResize);
  splitter.addEventListener("pointercancel", () => {
    if (resize) updatePanelWidth(resize.initial);
    finishResize();
  });
  splitter.addEventListener("keydown", event => {
    let next;
    if (event.key === "ArrowLeft") next = panelWidth + 3;
    else if (event.key === "ArrowRight") next = panelWidth - 3;
    else if (event.key === "Home") next = 28;
    else if (event.key === "End") next = 70;
    else return;
    event.preventDefault();
    updatePanelWidth(next);
    save();
    locateAfterResize();
  });
  function render(focus = false) {
    const current = history[history.length - 1];
    if (focus && mode === "graph" && current >= mappedSectionCount) mode = "split";
    document.querySelectorAll("[data-section]").forEach(section => {
      section.hidden = Number(section.dataset.section) !== current;
    });
    document.querySelectorAll("[data-select-section]").forEach(button => {
      button.setAttribute("aria-current", String(Number(button.dataset.selectSection) === current));
    });
    picker.value = String(current);
    document.getElementById("reader-back").disabled = history.length < 2;
    renderLayout();
    const trail = document.getElementById("reader-history");
    trail.replaceChildren();
    history.slice(-8).forEach((index, offset) => {
      const position = Math.max(0, history.length - 8) + offset;
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = labels[index];
      button.title = "Return to visited section " + labels[index];
      button.setAttribute("aria-current", String(position === history.length - 1));
      button.addEventListener("click", () => {
        history = history.slice(0, position + 1);
        render(true);
      });
      trail.append(button);
    });
    document.dispatchEvent(new CustomEvent("dialogue-section-selected", { detail: current }));
    save();
    if (focus && mode !== "graph" && !document.getElementById("graph-read-panel").hidden) {
      document.querySelector(`[data-section="${current}"] h2`)?.focus();
    }
  }
  function follow(index) {
    if (!validIndex(index)) return;
    if (history.at(-1) !== index) {
      history.push(index);
      history = history.slice(-100);
    }
    render(true);
  }
  document.querySelectorAll("[data-follow]").forEach(button => {
    button.addEventListener("click", () => follow(Number(button.dataset.follow)));
  });
  document.addEventListener("click", event => {
    const button = event.target.closest("[data-select-section]");
    if (button) follow(Number(button.dataset.selectSection));
  });
  document.addEventListener("dialogue-graph-select", event => follow(event.detail));
  picker.addEventListener("change", () => {
    follow(Number(picker.value));
    if (mode !== "dialogue") document.getElementById("dialogue-locate")?.click();
  });
  inspector.addEventListener("click", () => setMode(mode === "graph" ? "split" : "graph", true));
  document.getElementById("close-dialogue").addEventListener("click", () => setMode("graph"));
  expand.addEventListener("click", () => setMode(mode === "dialogue" ? "split" : "dialogue", true));
  document.getElementById("graph-back-to-map").addEventListener("click", () => {
    if (mode === "dialogue") setMode("split");
    flowPane.scrollIntoView({ block: "start" });
  });
  document.addEventListener("dialogue-panel-open", event => {
    setMode(mode === "graph" ? "split" : mode, event.detail === true);
  });
  outlineToggle.addEventListener("click", () => {
    const next = mode === "graph" || !outlineIsOpen();
    if (wideReader.matches) wideOutlinePreference = next;
    else narrowOutlinePreference = next;
    if (mode === "graph") setMode("split", true);
    else { renderLayout(); save(); }
    if (next) filter.focus();
  });
  wideReader.addEventListener("change", () => renderLayout());
  let lastWide = wideSplit.matches;
  function syncSplitWidth() {
    const wide = wideSplit.matches;
    if (wide === lastWide) return;
    lastWide = wide;
    renderLayout();
    locateAfterResize();
  }
  wideSplit.addEventListener("change", syncSplitWidth);
  window.addEventListener("resize", syncSplitWidth);
  document.getElementById("reader-back").addEventListener("click", () => {
    if (history.length > 1) history.pop();
    render(true);
  });
  document.getElementById("reader-restart").addEventListener("click", () => {
    history = [history[history.length - 1]];
    render(true);
  });
  render();
  // Workbench layout can settle after a visibility change. Recenter using
  // the actual canvas width, including when animation frames are throttled.
  const graphElement = document.getElementById("dialogue-graph");
  if (graphElement) {
    let lastWidth = graphElement.clientWidth;
    new ResizeObserver(() => {
      const width = graphElement.clientWidth;
      if (width === lastWidth) return;
      lastWidth = width;
      if (width && !resize) locateAfterResize();
    }).observe(graphElement);
  }
}

module.exports = { installReader };
