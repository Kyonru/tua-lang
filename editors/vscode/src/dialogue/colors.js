"use strict";

const vscode = require("vscode");
const { isStaleDocumentResponse } = require("../shared/documents");

// Preserve grammar foreground colors. An authored accent underlines the
// speaker token, which keeps the text readable in both light and dark themes.
function registerDialogueColors(getClient) {
  if (!vscode.window.createTextEditorDecorationType || !vscode.window.onDidChangeVisibleTextEditors) {
    return { refresh() {}, acceptPreview() {}, dispose() {} };
  }
  const types = new Map();
  let sequence = 0;
  let timer;
  let disposed = false;
  const visible = () => vscode.window.visibleTextEditors.filter(editor => editor.document.languageId === "tdialogue");
  const valid = value => /^#[0-9a-f]{6}$/i.test(value || "");
  const forColor = color => {
    if (!types.has(color)) {
      types.set(color, vscode.window.createTextEditorDecorationType({
        borderColor: color, borderStyle: "solid", borderWidth: "0 0 2px 0",
      }));
    }
    return types.get(color);
  };
  function apply(editor, items) {
    const colors = new Map();
    for (const item of items) {
      if (!valid(item.color) || !item.range) continue;
      if (!colors.has(item.color) && colors.size >= 64) continue;
      const ranges = colors.get(item.color) || [];
      ranges.push(new vscode.Range(item.range.start.line, item.range.start.character, item.range.end.line, item.range.end.character));
      colors.set(item.color, ranges);
    }
    for (const [color, ranges] of colors) editor.setDecorations(forColor(color), ranges);
    for (const [color, type] of types) if (!colors.has(color)) editor.setDecorations(type, []);
    return colors.keys();
  }
  function clear() {
    for (const type of types.values()) type.dispose();
    types.clear();
  }
  async function render(retry = true) {
    const current = ++sequence;
    const client = getClient();
    const editors = visible();
    if (!client || !editors.length) return clear();
    const responses = await Promise.all(editors.map(async editor => {
      try {
        return { editor, response: await client.sendRequest("tua/dialogueColors", { textDocument: { uri: editor.document.uri.toString() } }) };
      } catch {
        return { editor, response: null };
      }
    }));
    if (disposed || current !== sequence || client !== getClient()) return;
    const used = new Set();
    let stale = false;
    for (const { editor, response } of responses) {
      if (response && isStaleDocumentResponse(response, editor.document)) {
        stale = true;
        continue;
      }
      for (const color of apply(editor, response?.colors || [])) used.add(color);
    }
    if (stale) {
      if (retry) timer = setTimeout(() => void render(false), 250);
      return;
    }
    for (const [color, type] of types) if (!used.has(color)) { type.dispose(); types.delete(color); }
  }
  function refresh() {
    sequence++;
    clearTimeout(timer);
    timer = setTimeout(() => void render(), 250);
  }
  // The preview already resolved the same character metadata at this version.
  // Reuse it immediately instead of waiting for a second analysis request.
  function acceptPreview(document, response) {
    if (disposed || isStaleDocumentResponse(response, document)) return;
    sequence++;
    clearTimeout(timer);
    const editors = visible();
    const items = (response.preview?.sections || []).flatMap(section => section.lines.flatMap(line =>
      line.character?.color && line.speakerRange ? [{ color: line.character.color, range: line.speakerRange }] : []));
    for (const editor of editors) {
      if (editor.document.uri.toString() === document.uri.toString()) apply(editor, items);
    }
    if (editors.some(editor => editor.document.uri.toString() !== document.uri.toString())) refresh();
    else {
      const used = new Set(items.map(item => item.color));
      for (const [color, type] of types) if (!used.has(color)) { type.dispose(); types.delete(color); }
    }
  }
  const watcher = vscode.workspace.createFileSystemWatcher("**/*.{tua,luau,lua}");
  const subscriptions = [
    vscode.window.onDidChangeVisibleTextEditors(refresh),
    vscode.workspace.onDidChangeTextDocument(event => {
      if (["tdialogue", "tua", "luau", "lua"].includes(event.document.languageId)) refresh();
    }),
    vscode.workspace.onDidCloseTextDocument(document => {
      if (["tdialogue", "tua", "luau", "lua"].includes(document.languageId)) refresh();
    }),
    watcher.onDidChange(refresh), watcher.onDidCreate(refresh), watcher.onDidDelete(refresh), watcher,
  ];
  refresh();
  return { refresh, acceptPreview, dispose() {
    disposed = true;
    sequence++;
    clearTimeout(timer);
    subscriptions.forEach(item => item.dispose());
    clear();
  } };
}

module.exports = { registerDialogueColors };
