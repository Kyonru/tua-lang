"use strict";

const { indexCards, findCards } = require("./find-index");

// Keep the query, highlighted card and temporary camera local to this split.
// Browsing results must not change the Inspector, drafts or VS Code selection.
function createFinder(canvas, getState, accept, source) {
  const byId = id => document.getElementById(id);
  const toggle = byId("find-nodes");
  const panel = byId("graph-find");
  const query = byId("find-query");
  const count = byId("find-count");
  const results = byId("find-results");
  const help = byId("find-help");
  const prev = byId("find-prev");
  const next = byId("find-next");
  const openSource = byId("find-source");
  let saved;
  let index = [];
  let matches = [];
  let cursor = 0;
  let revision;
  let frame;

  function update() {
    const current = matches[cursor];
    const { pending, scope } = getState();
    const searching = !!query.value.trim();
    count.textContent = current ? (cursor + 1) + " / " + matches.length
      : pending ? "Updating…" : searching ? "No matches" : "";
    prev.disabled = next.disabled = matches.length < 2;
    openSource.hidden = !current || current.node.kind === "draft";
    help.textContent = current ? "Click to select · Esc to return"
      : scope ? "Searching " + scope : "Operations, names, GLSL and drafts";
    results.replaceChildren();
    // Show a sliding window so a common term never mounts thousands of rows.
    const first = Math.max(0, Math.min(cursor - 1, matches.length - 3));
    matches.slice(first, first + 3).forEach((card, i) => {
      const button = document.createElement("button");
      button.type = "button";
      button.title = card.label + " · " + card.location;
      button.setAttribute("aria-current", String(card === current));
      const title = document.createElement("span");
      title.textContent = card.label;
      const location = document.createElement("small");
      location.textContent = card.location;
      button.append(title, location);
      button.onclick = () => {
        if (matches[first + i] !== card) return;
        close(false);
        accept(card);
      };
      results.append(button);
    });
    query.setAttribute("aria-description", current ? current.label + " · " + current.location : help.textContent);
    canvas.markMatches(matches, current);
    cancelAnimationFrame(frame);
    if (current) {
      frame = requestAnimationFrame(() => canvas.showMatch(current.id, panel.offsetHeight + 20));
    } else if (!pending) canvas.returnTo(saved);
  }

  function search(keep) {
    matches = findCards(index, query.value);
    cursor = keep ? Math.max(0, matches.findIndex(card => card.id === keep)) : 0;
    update();
  }

  function refresh() {
    if (panel.hidden) return;
    const state = getState();
    const keep = !state.pending && revision === state.version && matches[cursor]?.id;
    revision = state.version;
    index = state.pending ? [] : indexCards(state.entries, state.nodes, state.sourceText);
    search(keep);
  }

  function open() {
    if (panel.hidden) {
      canvas.endIsolation();
      saved = canvas.viewport();
      panel.hidden = false;
      toggle.setAttribute("aria-expanded", "true");
      refresh();
    }
    query.focus();
    query.select();
  }

  function close(restore) {
    if (panel.hidden) return;
    cancelAnimationFrame(frame);
    panel.hidden = true;
    toggle.setAttribute("aria-expanded", "false");
    index = [];
    matches = [];
    results.replaceChildren();
    canvas.markMatches([]);
    if (restore) {
      canvas.returnTo(saved);
      toggle.focus({ preventScroll: true });
    }
    saved = undefined;
  }

  function step(delta) {
    if (!matches.length) return;
    cursor = (cursor + delta + matches.length) % matches.length;
    update();
    query.focus();
  }

  function reveal() {
    const card = matches[cursor];
    if (!card || card.node.kind === "draft" || getState().pending) return;
    close(false);
    source(card);
  }

  toggle.onclick = () => panel.hidden ? open() : close(true);
  byId("find-close").onclick = () => close(true);
  openSource.onclick = reveal;
  prev.onclick = () => step(-1);
  next.onclick = () => step(1);
  query.oninput = () => search();
  document.addEventListener("keydown", event => {
    if (event.isComposing || event.defaultPrevented || document.querySelector("dialog[open]")) return;
    const shortcut = event.metaKey || event.ctrlKey;
    if (shortcut && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "f") {
      if (event.target !== query && event.target.closest("textarea,input,select,[contenteditable]")) return;
      open();
    } else if (!panel.hidden && event.key === "Escape") {
      close(true);
    } else if (event.target === query && event.key === "Enter" && event.altKey) {
      reveal();
    } else if (event.target === query && event.key === "Enter" && shortcut) {
      const card = matches[cursor];
      if (card) {
        close(false);
        accept(card);
      }
    } else if (event.target === query && ["Enter", "ArrowDown", "ArrowUp"].includes(event.key)) {
      step(event.shiftKey || event.key === "ArrowUp" ? -1 : 1);
    } else return;
    event.preventDefault();
    event.stopPropagation();
  }, true);
  document.addEventListener("pointerdown", event => {
    if (!panel.hidden && !panel.contains(event.target) && !toggle.contains(event.target)) close(false);
  }, true);
  return { refresh, active: () => !panel.hidden };
}

module.exports = { createFinder };
