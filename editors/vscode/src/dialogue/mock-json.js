"use strict";

const MOCK_JSON_STYLES = `
  .mock-json-editor {
    position: relative; min-width: 0; border-radius: 4px;
    background: var(--vscode-input-background);
  }
  .mock-json-editor > textarea, .mock-json-editor > .mock-json-highlight {
    box-sizing: border-box; padding: 10px; margin: 0;
    font: var(--vscode-editor-font-size, 13px)/1.6 var(--vscode-editor-font-family, monospace);
    font-variant-ligatures: none; font-weight: 400; tab-size: 2; letter-spacing: normal;
    white-space: pre; overflow-wrap: normal; word-break: normal; text-align: left;
  }
  .mock-json-editor > textarea {
    position: relative; display: block; width: 100%; max-width: none;
    background: transparent; color: transparent; caret-color: var(--vscode-editorCursor-foreground, var(--vscode-input-foreground));
    overflow: auto; resize: vertical;
  }
  .mock-json-editor > textarea::selection {
    color: var(--vscode-editor-selectionForeground, var(--vscode-input-foreground));
    background: var(--vscode-editor-selectionBackground);
  }
  .mock-json-editor > .mock-json-highlight {
    position: absolute; overflow: hidden; pointer-events: none; user-select: none;
    border: 0; border-radius: 0; background: transparent; color: var(--vscode-input-foreground);
  }
  .mock-json-key { color: var(--vscode-charts-blue, var(--vscode-textLink-foreground)); }
  .mock-json-string { color: var(--vscode-charts-orange, var(--vscode-input-foreground)); }
  .mock-json-number { color: var(--vscode-charts-green, var(--vscode-input-foreground)); }
  .mock-json-keyword { color: var(--vscode-charts-purple, var(--vscode-input-foreground)); }
  @media (forced-colors: active) {
    .mock-json-editor > textarea { color: CanvasText; caret-color: CanvasText; }
    .mock-json-editor > .mock-json-highlight { visibility: hidden; }
  }
`;

// Serialized into the two dialogue webviews. Keep typing unrestricted and
// format only on explicit actions or when the editor loses focus.
function installMockJsonEditor(input, formatButton, status) {
  // Keep the native textarea for input, accessibility, IME, selection and undo.
  // The decorative layer mirrors its text and scroll position.
  const editor = document.createElement("div");
  editor.className = "mock-json-editor";
  const highlight = document.createElement("pre");
  highlight.className = "mock-json-highlight";
  highlight.setAttribute("aria-hidden", "true");
  input.before(editor);
  editor.append(highlight, input);
  input.wrap = "off";
  function syncScroll() {
    highlight.scrollTop = input.scrollTop;
    highlight.scrollLeft = input.scrollLeft;
  }
  function syncSize() {
    highlight.style.left = input.clientLeft + "px";
    highlight.style.top = input.clientTop + "px";
    highlight.style.width = input.clientWidth + "px";
    highlight.style.height = input.clientHeight + "px";
    syncScroll();
  }
  let highlightedText;
  function renderHighlight() {
    const text = input.value;
    if (text === highlightedText) return;
    highlightedText = text;
    const fragment = document.createDocumentFragment();
    // Tokenize even unfinished JSON. Invalid tokens remain ordinary text.
    const tokens = /"(?:\\[^\r\n]|[^"\\\r\n])*"?|[^\s{}\[\],:"]+|[{}\[\],:]/g;
    const keySuffix = /\s*:/y;
    let cursor = 0;
    for (const match of text.matchAll(tokens)) {
      const token = match[0];
      if (match.index > cursor) fragment.append(text.slice(cursor, match.index));
      cursor = match.index + token.length;
      let kind;
      if (token.startsWith('"')) {
        keySuffix.lastIndex = cursor;
        kind = token.endsWith('"') && keySuffix.test(text) ? "key" : "string";
      }
      else if (token === "true" || token === "false" || token === "null") kind = "keyword";
      else if (/^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?$/.test(token)) kind = "number";
      if (kind) {
        const span = document.createElement("span");
        span.className = "mock-json-" + kind;
        span.textContent = token;
        fragment.append(span);
      } else fragment.append(token);
    }
    fragment.append(text.slice(cursor));
    if (text.endsWith("\n")) fragment.append("\u200b");
    highlight.replaceChildren(fragment);
    syncSize();
  }
  let frame;
  function scheduleHighlight() {
    if (frame !== undefined) return;
    frame = requestAnimationFrame(() => {
      frame = undefined;
      renderHighlight();
    });
  }
  input.addEventListener("scroll", syncScroll, { passive: true });
  new ResizeObserver(syncSize).observe(input);
  function resize() {
    input.rows = Math.max(8, Math.min(18, input.value.split("\n").length + 1));
  }
  function format() {
    try {
      const text = JSON.stringify(JSON.parse(input.value), null, 2);
      const encoder = new TextEncoder();
      if (encoder.encode(input.value).length > 65536) throw new Error("Mock JSON exceeds 64 KiB.");
      if (encoder.encode(text).length > 65536) {
        status.textContent = "The formatted version exceeds 64 KiB. Keeping the compact JSON.";
        input.removeAttribute("aria-invalid");
        scheduleHighlight();
        return true;
      }
      if (text !== input.value) {
        input.value = text;
        input.dispatchEvent(new Event("input", { bubbles: true }));
      }
      status.textContent = "";
      input.removeAttribute("aria-invalid");
      resize();
      scheduleHighlight();
      return true;
    } catch (error) {
      status.textContent = error.message;
      input.setAttribute("aria-invalid", "true");
      scheduleHighlight();
      return false;
    }
  }
  function reset(value) {
    input.value = value;
    input.dispatchEvent(new Event("input", { bubbles: true }));
    format();
  }
  input.addEventListener("input", () => {
    status.textContent = "";
    input.removeAttribute("aria-invalid");
    scheduleHighlight();
  });
  input.addEventListener("blur", format);
  formatButton.addEventListener("click", format);
  resize();
  renderHighlight();
  return { format, reset };
}

module.exports = { installMockJsonEditor, MOCK_JSON_STYLES };
