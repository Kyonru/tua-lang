"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueAuthoring(mainPath) {
  const root = path.join(path.dirname(mainPath), "dialogue-authoring");
  fs.mkdirSync(root, { recursive: true });
  fs.writeFileSync(path.join(root, "tua.toml"), `language = "luau"
source = "."

[i18n]
enabled = true

[[i18n.catalogs]]
locale = "en"
path = "en.lua"
`);
  const write = (name, source) => fs.writeFileSync(path.join(root, name), source);
  write("en.lua", `return { en = { qualification = { hello = "Hello %{name}", go = "Go", bye = "Bye", taken = "Taken" } } }
`);
  write("use.tua", `return I18n.t("qualification.hello", { name = "Player" })
`);
  const cast = `return { Guide = { name = "Guide", expressions = { happy = { portrait = "happy.png" } } } }
`;
  write("characters.tua", cast);
  write("forward.luau", `return require("characters")
`);
  write("context.tua", `return Dialogue.context({
  facts = Save.shape(Save.record({ name = Save.string("") })),
  locals = Save.shape(Save.record({})),
})
`);
  const source = `@dialogue 1
@text rich
@characters Cast "forward"
@context "context"
@bind name context.name
[start]
// @id qualification.hello
Cast.Guide: [em]Hello[/em] %{name}
@expression happy
@event shown 0.2 portrait.pulse
@timing hold 3 fade 0.35
// @id qualification.go
-> Go [target:done]
@visible context.name != ""
@fallback done
[done]
// @id qualification.bye
: Bye (end)
`;
  write("scene.tdialogue", source);
  const document = await vscode.workspace.openTextDocument(path.join(root, "scene.tdialogue"));
  await vscode.window.showTextDocument(document, { preview: false });
  const position = (text, offset = text.length) => {
    const start = document.getText().indexOf(text);
    assert(start >= 0, `missing token ${text}`);
    return document.positionAt(start + offset);
  };
  async function completion(token, label) {
    return waitFor(async () => {
      const list = await vscode.commands.executeCommand("vscode.executeCompletionItemProvider", document.uri, position(token));
      return list?.items.some(item => (typeof item.label === "string" ? item.label : item.label.label) === label);
    }, `dialogue completion ${label}`, 20000);
  }
  async function replace(doc, text) {
    const edits = new vscode.WorkspaceEdit();
    edits.replace(doc.uri, new vscode.Range(doc.positionAt(0), doc.positionAt(doc.getText().length)), text);
    assert(await vscode.workspace.applyEdit(edits));
  }
  await completion("Cast.Gu", "Guide");
  await completion("@express", "@expression");
  await completion("context.na", "name");
  await completion("@expression ha", "happy");
  await completion("[target:do", "done");
  await completion("%{na", "name");
  await waitFor(async () => {
    const hover = await vscode.commands.executeCommand("vscode.executeHoverProvider", document.uri, position("Cast.Guide", 7));
    return hover?.some(item => item.contents.some(value => (value.value || String(value)).includes("Display name: Guide")));
  }, "dialogue character hover");
  const directiveHover = await vscode.commands.executeCommand("vscode.executeHoverProvider", document.uri, position("@expression", 2));
  assert(directiveHover.some(item => item.contents.some(value => (value.value || String(value)).includes("@expression worried"))));
  const targetHover = await vscode.commands.executeCommand("vscode.executeHoverProvider", document.uri, position("[target:done]", 9));
  assert(targetHover.some(item => item.contents.some(value => (value.value || String(value)).includes("Opening line"))));
  if (process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) await captureHighlighting();
  const definitions = await vscode.commands.executeCommand("vscode.executeDefinitionProvider", document.uri, position("Cast.Guide", 7));
  assert(definitions.some(item => (item.targetUri || item.uri).fsPath.endsWith("characters.tua")));
  const references = await vscode.commands.executeCommand("vscode.executeReferenceProvider", document.uri, position("qualification.hello", 16));
  assert.equal(new Set(references.map(item => item.uri.fsPath)).size, 3);
  const rename = await vscode.commands.executeCommand("vscode.executeDocumentRenameProvider", document.uri, position("qualification.hello", 16), "welcome");
  assert.equal(rename.entries().length, 3);
  assert(await vscode.workspace.applyEdit(rename));
  assert(document.getText().includes("// @id qualification.welcome"));
  assert(document.getText().includes("[target:done]"));
  const catalog = await vscode.workspace.openTextDocument(path.join(root, "en.lua"));
  const use = await vscode.workspace.openTextDocument(path.join(root, "use.tua"));
  assert(catalog.getText().includes("welcome"));
  assert(use.getText().includes("qualification.welcome"));
  // An unsaved catalog conflict must reject a second refactor.
  await replace(catalog, catalog.getText().replace("taken", "conflict"));
  await waitFor(async () => {
    try {
      const conflict = await vscode.commands.executeCommand("vscode.executeDocumentRenameProvider", document.uri, position("qualification.welcome", 16), "conflict");
      return !conflict || conflict.size === 0;
    } catch { return true; }
  }, "unsaved catalog conflict blocks rename", 20000);
  const characters = await vscode.workspace.openTextDocument(path.join(root, "characters.tua"));
  await replace(characters, cast.replaceAll("Guide", "GuideChanged"));
  await completion("Cast.Gu", "GuideChanged");
  await replace(characters, cast);
  await characters.save();
  // Closed imported module deletion and watch-driven rebuild must refresh diagnostics.
  const missingImport = () => vscode.languages.getDiagnostics(document.uri).some(item =>
    item.code === "TL4002" && item.message.includes('"forward"') &&
    document.getText(item.range) === "forward",
  );
  fs.unlinkSync(path.join(root, "forward.luau"));
  await waitFor(missingImport, "deleted dialogue import", 20000);
  write("forward.luau", `return require("characters")
`);
  await waitFor(() => !missingImport(), "recreated dialogue import", 20000);
  await completion("Cast.Gu", "Guide");
  const branch = `@dialogue 1
@context "context"
[start]
@branch true [target:yes] [else:no]
[yes]
// @id qualification.yes
: Yes (end)
[no]
// @id qualification.no
: No (end)
`;
  await replace(document, branch);
  await waitFor(() => vscode.languages.getDiagnostics(document.uri).some(item => item.message.includes("`no` is unreachable")), "constant branch diagnostic", 20000);
  await replace(document, branch.replace("@dialogue 1", "@dialogue 1\n@entry no"));
  await waitFor(() => !vscode.languages.getDiagnostics(document.uri).some(item => item.message.includes("unreachable")), "external entry clears warning", 20000);
  const flowRename = await vscode.commands.executeCommand("vscode.executeDocumentRenameProvider", document.uri, position("@entry no", 8), "external");
  assert.equal(flowRename.entries()[0][1].length, 3);
  await replace(document, '@dialogue 1\n[start]\n@wait 1 [target:');
  await completion("[target:", "start");
  await replace(document, "@dialogue 1\n@document qualification\n[start]\n: Hello (end)\n");
  const fix = await waitFor(async () => {
    const actions = await vscode.commands.executeCommand("vscode.executeCodeActionProvider", document.uri, new vscode.Range(3, 0, 3, 13), "quickfix");
    return actions?.find(action => action.title.includes("Add dialogue text ID") && action.edit);
  }, "missing dialogue identity quick fix", 20000);
  assert(await vscode.workspace.applyEdit(fix.edit));
  assert(document.getText().includes("// @id qualification.start.line"));
  await replace(document, "@dialogue 1\n[start]\n// @id qualification.hi\n: Hello\n// @id qualification.go\n-> Continue [target:dome]\n[done]\n// @id qualification.goodbye\n: Bye (end)\n");
  const targetFix = await waitFor(async () => {
    const actions = await vscode.commands.executeCommand("vscode.executeCodeActionProvider", document.uri, new vscode.Range(5, 0, 5, 25), "quickfix");
    return actions?.find(action => action.title.includes("Replace target `dome` with `done`") && action.edit);
  }, "mistyped dialogue target quick fix", 20000);
  assert(await vscode.workspace.applyEdit(targetFix.edit));
  assert(document.getText().includes("[target:done]"));
  await replace(document, source.split("\n").map(line => line ? "  " + line : line).join("\n"));
  const formatting = await vscode.commands.executeCommand("vscode.executeFormatDocumentProvider", document.uri, { tabSize: 2, insertSpaces: true });
  assert(Array.isArray(formatting) && formatting.length > 0);
  const formatEdit = new vscode.WorkspaceEdit();
  formatEdit.set(document.uri, formatting);
  assert(await vscode.workspace.applyEdit(formatEdit));
  assert.equal(document.getText(), source);
  console.log("REAL_SERVER_DIALOGUE_AUTHORING completion, hover, definition, cross-file references/rename/conflicts, unsaved imports/catalogs, module deletion/recreation, branch diagnostics, quick fixes and incomplete edits passed");
}

async function captureHighlighting() {
  const output = process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS;
  fs.mkdirSync(output, { recursive: true });
  const targets = await (await fetch(`http://127.0.0.1:${process.env.TUA_REAL_SERVER_CDP_PORT}/json/list`)).json();
  const page = targets.find(target => target.type === "page");
  assert(page, "native editor debugger target");
  const browser = await BrowserSession.connect(page.webSocketDebuggerUrl);
  const configuration = vscode.workspace.getConfiguration("workbench");
  const previous = configuration.inspect("colorTheme").globalValue;
  try {
    await vscode.commands.executeCommand("notifications.clearAll");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    for (const [theme, className] of [["Default Dark Modern", "vs-dark"], ["Light Modern", "vs"], ["Default High Contrast", "hc-black"]]) {
      await configuration.update("colorTheme", theme, vscode.ConfigurationTarget.Global);
      await waitFor(() => browser.evaluate(`document.querySelector(".monaco-workbench").classList.contains(${JSON.stringify(className)})`), "dialogue source theme");
      const image = await browser.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(output, `dialogue-source-${className}.png`), Buffer.from(image.data, "base64"));
    }
  } finally {
    await configuration.update("colorTheme", previous, vscode.ConfigurationTarget.Global);
    browser.dispose();
  }
}

module.exports = { verifyDialogueAuthoring };
