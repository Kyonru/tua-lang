"use strict";

const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const vscode = require("vscode");
const { verifyDialoguePreview } = require("./suite/dialogue-preview");
const { previewContext } = require("./suite/graph-previews");
const { BrowserSession, waitFor } = require("../webview/cdp");

function position(document, text, prefix) {
  const offset = document.getText().indexOf(text);
  assert(offset >= 0, text);
  return document.positionAt(offset + prefix.length);
}

async function eventually(request, validate, label) {
  let latest;
  for (let i = 0; i < 80; i++) {
    try {
      latest = await request();
      if (validate(latest)) return latest;
    } catch (error) {
      latest = String(error);
    }
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  throw new Error(label + ": " + JSON.stringify(latest));
}

function label(item) {
  return typeof item.label === "string" ? item.label : item.label.label;
}

async function verifyStore(main, root) {
  const provider = await vscode.workspace.openTextDocument(path.join(root, "src/state.luau"));
  const uri = main.uri;
  const key = position(main, 'watch("paused"', 'watch("pa');
  await eventually(() => vscode.commands.executeCommand("vscode.executeHoverProvider", uri, key),
    result => result?.some(item => item.contents.some(text => (text.value || text).includes("boolean"))),
    "checked Store key hover");
  await eventually(() => vscode.commands.executeCommand("vscode.executeDefinitionProvider", uri, key),
    result => result?.some(location => {
      const target = location.targetUri || location.uri;
      const range = location.targetSelectionRange || location.range;
      return target?.toString() === provider.uri.toString() && provider.getText(range) === "paused";
    }), "Store key definition in the imported initial table");
  await eventually(() => vscode.commands.executeCommand("vscode.executeSignatureHelpProvider", uri, key),
    result => {
      const selected = result?.signatures?.[result.activeSignature];
      return result?.signatures?.length === 2 && selected?.label.includes('key: "paused"') &&
        selected.label.includes("boolean, boolean");
    }, "Store key-specific callback signature");
  const originalMain = main.getText();
  await replace(main, originalMain.replace('watch("paused"', 'watch(""'));
  const emptyKey = position(main, 'watch(""', 'watch("');
  await eventually(() => vscode.commands.executeCommand("vscode.executeCompletionItemProvider", uri, emptyKey),
    result => result?.items?.map(label).sort().join(",") === "paused,score", "Store watcher key completion");
  await replace(main, originalMain);
  const emittedState = position(main, "state.paused", "state.");
  await eventually(() => vscode.commands.executeCommand("vscode.executeCompletionItemProvider", uri, emittedState, "."),
    result => result?.items?.map(label).sort().join(",") === "paused,score",
    "Store state fields from the imported Signal emitter reach the unannotated listener");
  const signalField = position(main, "state.paused", "state.pau");
  const signalType = type => () => vscode.commands.executeCommand("vscode.executeHoverProvider", uri, signalField)
    .then(result => result?.some(item => item.contents.some(text => (text.value || text).includes(type))));
  await eventually(signalType("boolean"), Boolean, "checked Store field type in the unannotated Signal listener");
  const originalStore = provider.getText();
  await replace(provider, originalStore.replace("paused = false", 'paused = "ready"'));
  await eventually(() => vscode.languages.getDiagnostics(uri), result => result.some(item =>
    String(item.code?.value ?? item.code) === "TL1100" && item.message.includes("string") && item.message.includes("boolean")),
  "unannotated Store watcher after editing its provider");
  await eventually(signalType("string"), Boolean, "an unsaved Store edit updates the listener in another module");
  await replace(provider, originalStore);
  await eventually(() => vscode.languages.getDiagnostics(uri),
    result => !result.some(item => String(item.code?.value ?? item.code) === "TL1100"), "restored Store provider");
  assert.equal(fs.readFileSync(provider.uri.fsPath, "utf8"), originalStore, "Store overlay modified disk");
  console.log("REAL_ADOPTED_STORE checked imported keyed callback, completion, hover, signature, source navigation and Signal composition passed");
}

async function replace(document, text) {
  const edit = new vscode.WorkspaceEdit();
  edit.replace(document.uri, new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)), text);
  assert(await vscode.workspace.applyEdit(edit));
}

async function verifySignalPatternSignatures(root) {
  const sourcePath = path.join(root, "src/signal-patterns.luau");
  fs.writeFileSync(sourcePath, `local bus = signal()
bus:emit("ui:ready", 7)
local function handler(count: number)
  print(count)
end
bus:registerPattern("^ui:", handler)
bus:emitPattern("^ui:", 7)
bus:removePattern("^ui:", handler)
bus:clearPattern("^ui:")
`);
  const source = await vscode.workspace.openTextDocument(sourcePath);
  await vscode.window.showTextDocument(source);
  const calls = [
    ['registerPattern("^ui:", ', "handler: "],
    ['emitPattern("^ui:", ', "...: unknown"],
    ['removePattern("^ui:", ', "handler: "],
    ["clearPattern(", undefined]
  ];
  for (const [call, secondLabel] of calls) {
    const cursor = position(source, call, call);
    await eventually(() => vscode.commands.executeCommand("vscode.executeSignatureHelpProvider", source.uri, cursor),
      result => {
        const signature = result?.signatures?.[result.activeSignature];
        return signature?.label.includes("pattern: string") &&
          signature.parameters[0]?.label === "pattern: string" &&
          (secondLabel
            ? result.activeParameter === 1 && signature.parameters[1]?.label.startsWith(secondLabel)
            : signature.parameters.length === 1);
      }, `Signal pattern signature for ${call}`);
  }
  console.log("REAL_ADOPTED_SIGNAL_PATTERNS named pattern, handler and variadic payload signatures passed");
}

async function verifyLuaCatsInterop(root) {
  const providerPath = path.join(root, "src/annotated-motion.lua");
  const consumerPath = path.join(root, "src/annotated-motion-user.luau");
  const original = `---@class Motion
---@field x number
---@field advance fun(self: Motion, delta: number): number, boolean

---@param self Motion
---@param delta number
---@return number, boolean
local function advance(self, delta)
  self.x = self.x + delta
  return self.x, self.x >= 10
end

---@param x number
---@return Motion
local function new(x)
  return { x = x, advance = advance }
end

---@param value number
---@return number
---@overload fun(value: string): string
local function copy(value)
  return value
end

return { new = new, copy = copy }
`;
  fs.writeFileSync(providerPath, original);
  fs.writeFileSync(consumerPath, `local Motion = require("./annotated-motion")
local motion = Motion.new(8)
local x, reached = motion:advance(3)
local label = Motion.copy("ready")
local count = Motion.copy(7)
assert(x == 11 and reached and label == "ready" and count == 7)
`);
  const provider = await vscode.workspace.openTextDocument(providerPath);
  const consumer = await vscode.workspace.openTextDocument(consumerPath);
  await vscode.window.showTextDocument(consumer);
  const query = (command, text, prefix) => vscode.commands.executeCommand(command, consumer.uri,
    position(consumer, text, prefix));
  const signature = (call, check, message) => eventually(
    () => query("vscode.executeSignatureHelpProvider", call, call),
    result => check(result?.signatures?.[result.activeSignature]), message);
  await signature("motion:advance(", selected =>
    selected?.parameters?.length === 1 && /number\) -> \(number, boolean\)/.test(selected.label),
  "LuaCATS receiver and numeric argument with a two-value return");
  await signature('Motion.copy("', selected =>
    selected?.label.includes("string") && !selected.label.includes("number"),
  "LuaCATS string-specific overload");
  await eventually(() => query("vscode.executeHoverProvider", "x == 11 and reached", "x == 11 and rea"),
    result => result?.some(item => item.contents.some(value => (value.value || value).includes("boolean"))),
  "LuaCATS receiver method retains its second return in the consumer");
  await eventually(() => query("vscode.executeDefinitionProvider", "Motion.new(8)", "Motion.ne"),
    result => result?.some(location => {
      const uri = location.targetUri || location.uri;
      const range = location.targetSelectionRange || location.range;
      return uri?.toString() === provider.uri.toString() && provider.getText(range) === "new" &&
        /^return \{ new = new,/.test(provider.lineAt(range.start.line).text);
    }), "LuaCATS constructor points to its authored Lua source");
  const diagnostics = () => vscode.languages.getDiagnostics(consumer.uri);
  const mismatch = items => items.some(item => String(item.code?.value ?? item.code) === "TL1100" &&
    item.range.start.line === 2 && item.message.includes("number") && item.message.includes("string"));
  await replace(provider, original.replace("delta: number", "delta: string"));
  try {
    await eventually(diagnostics, mismatch, "edited LuaCATS receiver contract rejects the numeric call");
  } finally {
    await replace(provider, original);
  }
  await eventually(diagnostics, items => !mismatch(items), "restored LuaCATS receiver accepts the numeric call");
  assert.equal(fs.readFileSync(providerPath, "utf8"), original, "LuaCATS overlay modified disk");
  console.log("REAL_ADOPTED_LUACATS exact receiver, overloads, return pack, source links and overlays passed");
}

async function verifyGeneratedData(root) {
  const providerPath = path.join(root, "src/generated-rooms.tua");
  const consumerPath = path.join(root, "src/generated-rooms-user.luau");
  const original = `--!tua generated
---@class Room
---@field id number
---@field name string

---@type Room[]
local rooms = {
  { id = 1, name = "start" },
}
return rooms
`;
  fs.writeFileSync(providerPath, original);
  fs.writeFileSync(consumerPath, `local rooms = require("./generated-rooms")
local id = rooms[1].id
print(id)
`);
  const provider = await vscode.workspace.openTextDocument(providerPath);
  const consumer = await vscode.workspace.openTextDocument(consumerPath);
  await vscode.window.showTextDocument(consumer);
  const read = position(consumer, "rooms[1].id", "rooms[1].i");
  const hover = type => eventually(
    () => vscode.commands.executeCommand("vscode.executeHoverProvider", consumer.uri, read),
    result => result?.some(item => item.contents.some(value => (value.value || value).includes(type))),
    `generated Room field resolves ${type} through the import`);
  const diagnostics = () => vscode.languages.getDiagnostics(provider.uri);
  const rowMismatch = items => items.some(item => String(item.code?.value ?? item.code) === "TL1100" &&
    item.range.start.line === 7 && provider.getText(item.range) === "1");
  await hover("number");
  await replace(provider, original.replace("@field id number", "@field id string"));
  try {
    await hover("string");
    await eventually(diagnostics, rowMismatch, "the edited schema rejects the authored numeric row");
  } finally {
    await replace(provider, original);
  }
  await hover("number");
  await eventually(diagnostics, items => !rowMismatch(items), "restoring the schema clears the row diagnostic");
  assert.equal(fs.readFileSync(providerPath, "utf8"), original, "generated data overlay modified disk");
  console.log("REAL_ADOPTED_GENERATED_DATA LuaCATS rows and imported fields refresh from the authored schema");
}

async function verifyReadonlyBorrowing(root) {
  const providerPath = path.join(root, "src/readonly-state.luau");
  const consumerPath = path.join(root, "src/readonly-state-user.tua");
  fs.writeFileSync(providerPath, `export type Item = { child: { score: number } }
export type State = { items: { Item } }

local owned: State = { items = { { child = { score = 4 } } } }
local function borrow(): Readonly<State>
  return owned
end
return { borrow = borrow, owned = owned }
`);
  const original = `local State = require("./readonly-state")
local view = State.borrow()
local function change(owner: State.State)
  owner.items[1].child.score += 1
end

change(State.owned)
local total = 0
for _, item in ipairs(view.items) do
  local contribution = item.child.score
  total += contribution
end
assert(total == 5)
`;
  fs.writeFileSync(consumerPath, original);
  const consumer = await vscode.workspace.openTextDocument(consumerPath);
  await vscode.window.showTextDocument(consumer);
  const nestedRead = position(consumer, "item.child.score", "item.child.sco");
  await eventually(() => vscode.commands.executeCommand("vscode.executeHoverProvider", consumer.uri, nestedRead),
    result => result?.some(item => item.contents.some(value => (value.value || value).includes("number"))),
  "Readonly preserves the inferred nested element type across the import and iterator");
  const diagnostics = () => vscode.languages.getDiagnostics(consumer.uri)
    .filter(item => String(item.code?.value ?? item.code) === "TL1100");
  const writes = `change(State.owned)
view.items[1].child.score = 9
change(view)`;
  await replace(consumer, original.replace("change(State.owned)", writes));
  try {
    await eventually(diagnostics, items =>
      items.some(item => item.range.start.line === 7 && item.message.includes("read-only")) &&
      items.some(item => item.range.start.line === 8 && item.message.includes("State")),
    "Readonly diagnoses both a nested write and an escape into a mutable parameter");
  } finally {
    await replace(consumer, original);
  }
  await eventually(diagnostics, items => items.length === 0, "restored borrowed view permits the checked reads");
  assert.equal(fs.readFileSync(consumerPath, "utf8"), original, "Readonly overlay modified disk");
  console.log("REAL_ADOPTED_READONLY checked imported iteration, nested writes and mutable escape diagnostics passed");
}

async function verifyStateMachineCallbackSnippet(root) {
  const sourcePath = path.join(root, "src/state-callback-snippet.luau");
  const authored = `local flow = stateMachine({
  initial = "ready",
  events = {
    { name = "start", from = "ready", to = "active" },
  },
  callbacks = {
    onenter
  },
})
return flow
`;
  fs.writeFileSync(sourcePath, authored);
  const source = await vscode.workspace.openTextDocument(sourcePath);
  const editor = await vscode.window.showTextDocument(source);
  const start = position(source, "    onenter", "    ");
  const end = position(source, "    onenter", "    onenter");
  const completion = await eventually(async () => {
    const result = await vscode.commands.executeCommand("vscode.executeCompletionItemProvider", source.uri, end);
    return result?.items?.find(item => label(item) === "onenteractive");
  }, item => item?.insertText?.value?.includes("function(self, event, from, to, ...)"),
  "State Machine callback key offers an annotation-free editable snippet");
  const snippet = new vscode.SnippetString(completion.insertText.value.replace("$0", "print(event)"));
  assert(await editor.insertSnippet(snippet, new vscode.Range(start, end)));
  const event = position(source, "print(event)", "print(ev");
  await eventually(() => vscode.commands.executeCommand("vscode.executeHoverProvider", source.uri, event),
    result => result?.some(item => item.contents.some(value => (value.value || value).includes('event: "start"'))),
  "State Machine callback inserted by the installed editor has its configured event type");
  await replace(source, authored);
  assert.equal(fs.readFileSync(sourcePath, "utf8"), authored, "State Machine completion replay modified disk");
  console.log("REAL_ADOPTED_STATE_CALLBACK checked snippet insertion and inferred lifecycle event passed");
}

async function verifyStoreSave(root) {
  const provider = await vscode.workspace.openTextDocument(path.join(root, "src/profile.luau"));
  const consumer = await vscode.workspace.openTextDocument(path.join(root, "src/persistence.tua"));
  await vscode.window.showTextDocument(consumer);
  const member = position(consumer, "state.saved.score", "state.saved.");
  const complete = () => vscode.commands.executeCommand("vscode.executeCompletionItemProvider", consumer.uri, member, ".");
  const exactFields = fields => result => result?.items?.map(label).sort().join(",") === fields;
  const selectorError = () => vscode.languages.getDiagnostics(consumer.uri).find(item =>
    String(item.code?.value ?? item.code) === "TL1100" && item.message.includes("'score'") &&
    item.message.includes("points"));

  await eventually(complete, exactFields("mode,score"), "Save selector completes exactly the Store's persisted fields");
  const original = provider.getText();
  await replace(provider, original.replace("score = Save.number", "points = Save.number"));
  await eventually(selectorError, Boolean, "Save schema overlay diagnoses the old field inside the Store selector");
  await eventually(complete, exactFields("mode,points"), "Save schema overlay updates the Store selector completion");
  await replace(provider, original);
  await eventually(complete, exactFields("mode,score"), "restored Save schema updates the Store selector completion");
  await eventually(selectorError, error => !error, "restored Save schema clears the Store selector diagnostic");
  assert.equal(fs.readFileSync(provider.uri.fsPath, "utf8"), original, "Save schema overlay modified disk");
  console.log("REAL_ADOPTED_STORE_SAVE checked selector fields and unsaved cross-module schema updates passed");
}

async function verifyLooseLuauEditing(root) {
  const file = path.join(path.dirname(root), "loose.luau");
  const source = "--!strict\nlocal score = 12\nif true then\nlocal display: string = score\nprint(display)\nend\n";
  fs.writeFileSync(file, source);
  const document = await vscode.workspace.openTextDocument(file);
  await vscode.window.showTextDocument(document);
  const scorePosition = document.positionAt(source.lastIndexOf("score") + 1);
  await eventually(() => vscode.commands.executeCommand("vscode.executeHoverProvider", document.uri, scorePosition),
    result => result?.some(hover => hover.contents.some(content => /\bnumber\b/.test(content.value))),
    "standalone Luau hover in the installed editor");
  const typeErrors = () => vscode.languages.getDiagnostics(document.uri).filter(item =>
    (typeof item.code === "object" ? item.code.value : item.code) === "TL1100");
  await eventually(typeErrors, items => items.some(item => item.range.start.line === 3),
    "standalone Luau type diagnostic with authored range");
  await replace(document, source.replace("display: string", "display: number"));
  await eventually(typeErrors, items => items.length === 0, "standalone unsaved edit clears the type diagnostic");
  await replace(document, source);
  await eventually(() => vscode.commands.executeCommand("vscode.executeFormatDocumentProvider", document.uri,
    { tabSize: 2, insertSpaces: true }), result => {
    if (!result?.length) return false;
    const edits = result.map(edit => ({
      start: document.offsetAt(edit.range.start),
      end: document.offsetAt(edit.range.end),
      newText: edit.newText,
    })).sort((left, right) => right.start - left.start);
    let formatted = source;
    let nextStart = source.length;
    for (const edit of edits) {
      if (edit.end > nextStart) return false;
      formatted = formatted.slice(0, edit.start) + edit.newText + formatted.slice(edit.end);
      nextStart = edit.start;
    }
    return formatted === "--!strict\nlocal score = 12\nif true then\n  local display: string = score\n  print(display)\nend\n";
  },
  "standalone Luau format in the installed editor");
  assert.equal(fs.readFileSync(file, "utf8"), source);
  console.log("REAL_ADOPTED_LOOSE_EDIT standalone checked hover, unsaved diagnostics and formatting passed");
}

async function verifyUntitledLuauEditing() {
  const document = await vscode.workspace.openTextDocument({
    language: "tua",
    content: 'local face = "😀"; local utf_target = 1\nlocal use = utf_target\n',
  });
  await vscode.window.showTextDocument(document, { preview: false });
  assert.equal(document.uri.scheme, "untitled");

  const declaration = position(document, "utf_target =", "utf_target");
  await eventually(() => vscode.commands.executeCommand("vscode.executeHoverProvider", document.uri, declaration),
    result => result?.some(hover => hover.contents.some(content => /utf_target: number/.test(content.value))),
    "checked untitled hover after a UTF-16 surrogate pair");
  const usage = position(document, "use = utf_target", "use = ");
  await eventually(() => vscode.commands.executeCommand("vscode.executeDefinitionProvider", document.uri, usage),
    result => result?.some(location => {
      const target = location.targetUri || location.uri;
      const range = location.targetSelectionRange || location.range;
      return target?.toString() === document.uri.toString() && document.getText(range) === "utf_target";
    }), "untitled definition returns the original buffer and symbol range");
  await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
  console.log("REAL_ADOPTED_UNTITLED checked UTF-16 hover and definition passed");
}

async function verifyAssetInventory(root) {
  const textures = await vscode.workspace.openTextDocument(path.join(root, "src/textures.luau"));
  const imagePath = "assets/player.png";
  const missingPath = "assets/missing-player.png";
  const imageUri = vscode.Uri.file(path.join(root, "src", imagePath));
  const pathPosition = position(textures, imagePath, "assets/pl");
  await vscode.window.showTextDocument(textures);
  await eventually(() => vscode.commands.executeCommand("vscode.executeCompletionItemProvider", textures.uri, pathPosition),
    result => result?.items?.some(item => label(item) === imagePath), "asset path completion on a native LÖVE loader");
  await eventually(() => vscode.commands.executeCommand("vscode.executeHoverProvider", textures.uri, pathPosition),
    result => result?.some(item => item.contents.some(text => {
      const value = text.value || text;
      return value.includes(imagePath) && value.includes("902x902");
    })), "asset metadata hover on a native LÖVE loader");
  await vscode.commands.executeCommand("tua.assets.focus");
  const refresh = () => vscode.commands.executeCommand("tua.assets.refresh");
  const image = inventory => inventory?.assets?.find(asset => vscode.Uri.parse(asset.uri).toString() === imageUri.toString());
  const reference = inventory => image(inventory)?.references.find(item =>
    vscode.Uri.parse(item.uri).toString() === textures.uri.toString());
  const inventory = await eventually(refresh, reply => !!reference(reply), "Asset Explorer includes the authored .luau reference");
  assert.deepEqual(image(inventory).dimensions, { width: 902, height: 902 });
  assert.equal(await vscode.commands.executeCommand("tua.assets.preview", { asset: image(inventory) }), imageUri.toString());
  await eventually(() => vscode.window.tabGroups.all.flatMap(group => group.tabs),
    tabs => tabs.some(tab => tab.input?.uri?.toString() === imageUri.toString()), "the stock image preview opens the asset");
  await vscode.commands.executeCommand("tua.assets.openReference", { reference: reference(inventory) });
  // In a workbench with many preview groups VS Code can retain the previous
  // activeTextEditor while the tab group and selected source are current.
  await eventually(() => {
    const group = vscode.window.tabGroups.activeTabGroup;
    if (!(group.activeTab?.input instanceof vscode.TabInputText) ||
        group.activeTab.input.uri.toString() !== textures.uri.toString()) return undefined;
    return vscode.window.visibleTextEditors.find(editor => editor.viewColumn === group.viewColumn &&
      editor.document.uri.toString() === textures.uri.toString());
  },
    editor => editor?.document.uri.toString() === textures.uri.toString() && editor.selection.contains(pathPosition),
    "Asset Explorer opens the exact authored loader literal");
  const original = textures.getText();
  await replace(textures, original.replace(imagePath, missingPath));
  const missing = diagnostics => diagnostics.some(item =>
    String(item.code?.value ?? item.code) === "TL2004" && item.message.includes(missingPath));
  const diagnostics = () => vscode.languages.getDiagnostics(textures.uri);
  await eventually(diagnostics, missing, "the unsaved missing image is diagnosed on the loader");
  await eventually(refresh, reply => image(reply) && !reference(reply), "Asset Explorer uses the unsaved loader path");
  await replace(textures, original);
  await eventually(diagnostics, reply => !missing(reply), "restoring the valid path clears the missing-image diagnostic");
  await eventually(refresh, reply => !!reference(reply), "Asset Explorer restores the valid loader path");
  assert.equal(fs.readFileSync(textures.uri.fsPath, "utf8"), original, "asset overlay modified disk");
  console.log("REAL_ADOPTED_ASSET_INVENTORY native loader completion, metadata, preview, navigation and overlay diagnostics passed");
}

async function verifyLoveReturnPack(root) {
  const source = path.join(root, "src");
  fs.writeFileSync(path.join(source, "native-graphics.luau"), `local function load()
  local texture = love.graphics.newImage("assets/player.png")
  local pixels = love.image.newImageData("assets/player.png")
  return texture, pixels
end
return { load = load }
`);
  fs.writeFileSync(path.join(source, "native-graphics-exports.tua"), `local native = require("./native-graphics")
return { resources = { create = native.load } }
`);
  const pathToConsumer = path.join(source, "native-graphics-user.luau");
  const original = `local resources = require("./native-graphics-exports").resources
local create = resources.create
local texture, pixels = create()
texture:setFilter("nearest", "linear")
local width, height = pixels:getDimensions()
print(width, height)
`;
  fs.writeFileSync(pathToConsumer, original);
  const consumer = await vscode.workspace.openTextDocument(pathToConsumer);
  await vscode.window.showTextDocument(consumer);
  for (const [use, prefix, type] of [
    ["texture:setFilter", "te", /\bImage\b/],
    ["pixels:getDimensions", "pi", /\bImageData\b/],
    ["print(width, height)", "print(width, he", /\bnumber\b/]
  ]) {
    await eventually(() => vscode.commands.executeCommand("vscode.executeHoverProvider", consumer.uri,
      position(consumer, use, prefix)),
    result => result?.some(item => item.contents.some(value => type.test(value.value || value))),
    `native result type ${type} survives the alias and nested cross-module export`);
  }
  const diagnostics = () => vscode.languages.getDiagnostics(consumer.uri);
  const badMethod = items => items.some(item => item.range.start.line === 3 &&
    item.message.includes("setFilter") && item.message.includes("ImageData"));
  await replace(consumer, original.replace("texture:setFilter", "pixels:setFilter"));
  try {
    await eventually(diagnostics, badMethod, "the second object rejects the first object's method");
  } finally {
    await replace(consumer, original);
  }
  await eventually(diagnostics, items => !badMethod(items), "the original Image method clears the diagnostic");
  assert.equal(fs.readFileSync(pathToConsumer, "utf8"), original, "native return pack overlay modified disk");
  console.log("REAL_ADOPTED_LOVE_RETURNS exact cross-module Image, ImageData and numeric return types passed");
}

async function verifyNativeRun(root) {
  const project = path.join(root, "runtime-proof");
  const marker = path.join(project, "starts.txt");
  const main = await vscode.workspace.openTextDocument(path.join(project, "src/main.luau"));
  await vscode.window.showTextDocument(main, { preview: false });
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const target = await waitFor(async () => {
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    return targets.find(item => item.type === "page" && item.url.includes("workbench"));
  }, "the installed Run fixture workbench");
  const browser = await BrowserSession.connect(target.webSocketDebuggerUrl);
  const started = () => fs.existsSync(marker) ? fs.readFileSync(marker, "utf8") : "";
  const expected = { configurationName: "Native Luau run", console: true,
    instances: [{ name: "qualification", args: [marker, "launch-argument"] }] };
  try {
    const launched = await vscode.commands.executeCommand("tua.runLoveProject", expected);
    assert.equal(launched?.outputDirectory, path.join(project, "build"));
    await waitFor(() => started() === "started\n", "stock LÖVE start with configured arguments", 15000);
    await vscode.commands.executeCommand("tua.console.open");
    const line = position(main, "logger.info", "").line + 1;
    const consoleView = await require("./suite/graph-previews").previewContext(port, "Tua Game Console");
    try {
      await waitFor(() => consoleView.browser.evaluate(`Array.from(document.querySelectorAll('.row'))
        .some(row => row.getAttribute('aria-label')?.includes('NATIVE_LUAU_RUN') &&
          row.getAttribute('aria-label')?.includes('main.luau:${line}'))`, consoleView.context), "the mapped Game Console log", 15000);
    } finally { consoleView.browser.dispose(); }
    await vscode.commands.executeCommand("tua.restartLoveProject");
    await waitFor(() => started() === "started\nstarted\n", "stock LÖVE restart with the original configuration", 15000);
    assert.equal(await vscode.commands.executeCommand("tua.stopLoveProject"), true);
    await waitFor(() => vscode.tasks.taskExecutions.length === 0, "the stopped LÖVE task", 12000);
    assert.equal(started(), "started\nstarted\n");
  } finally {
    if (vscode.tasks.taskExecutions.length) await vscode.commands.executeCommand("tua.stopLoveProject");
    browser.dispose();
  }
  console.log("REAL_ADOPTED_RUN stock LÖVE Run, Restart, Stop and mapped Game Console passed");
}

async function verifyShaderUniforms(root) {
  const source = await vscode.workspace.openTextDocument(path.join(root, "src/shader-qualification.luau"));
  const uniforms = await vscode.workspace.openTextDocument(path.join(root, "src/assets/shader-uniforms.glsl"));
  await vscode.window.showTextDocument(source);
  const slot = position(source, '"strength"', '"str');
  const original = uniforms.getText();
  const diagnostics = () => vscode.languages.getDiagnostics(source.uri);
  const shaderError = items => items.some(item =>
    String(item.code?.value ?? item.code) === "TL2015" && item.message.includes("strength"));
  const hover = type => eventually(
    () => vscode.commands.executeCommand("vscode.executeHoverProvider", source.uri, slot),
    result => result?.some(item => item.contents.some(text => (text.value || text).includes(`extern ${type} strength`))),
    `shader hover resolves included ${type} uniform`
  );
  await hover("float");
  await eventually(() => vscode.commands.executeCommand(
    "vscode.executeCompletionItemProvider", source.uri, position(source, '"strength"', '"')),
    result => result?.items?.map(label).sort().join(",") === "pose,strength",
    "exact shader uniform completion");
  await eventually(() => vscode.commands.executeCommand("vscode.executeDefinitionProvider", source.uri, slot),
    result => result?.some(location => {
      const target = location.targetUri || location.uri;
      const range = location.targetSelectionRange || location.range;
      return target?.toString() === uniforms.uri.toString() && uniforms.getText(range) === "strength";
    }), "shader uniform definition opens the authored include");
  await replace(uniforms, original.replace("float", "bool"));
  try {
    await hover("bool");
    await eventually(diagnostics, shaderError, "unsaved included type change invalidates the numeric send");
  } finally {
    await replace(uniforms, original);
  }
  await hover("float");
  await eventually(diagnostics, items => !shaderError(items) &&
    items.every(item => String(item.code?.value ?? item.code) !== "TL1100"),
  "the restored shader accepts the numeric string and Transform");
  assert.equal(fs.readFileSync(uniforms.uri.fsPath, "utf8"), original, "shader overlay modified disk");
  console.log("REAL_ADOPTED_SHADER exact uniform types, included GLSL navigation and unsaved diagnostics passed");
}

async function verifyPartialEcsSchema(root) {
  const providerPath = path.join(root, "src/mixed-component.luau");
  const sourcePath = path.join(root, "src/mixed-motion.tua");
  const original = `local dynamicLabel = if tonumber("3") then "number" else "string"
return ECS.component("Motion", { coordinate = "number", value = dynamicLabel })
`;
  fs.writeFileSync(providerPath, original);
  fs.writeFileSync(sourcePath, `local Motion = require("./mixed-component")
local world = ECS.world()
local query = world:query({ Motion })
query:each(function(_, motion)
  print(motion.coordinate + 1, motion.value)
end)
`);
  const provider = await vscode.workspace.openTextDocument(providerPath);
  const source = await vscode.workspace.openTextDocument(sourcePath);
  await vscode.window.showTextDocument(source);
  const hover = (field, type) => eventually(
    () => vscode.commands.executeCommand("vscode.executeHoverProvider", source.uri,
      position(source, `motion.${field}`, "motion." + field.slice(0, 3))),
    result => result?.some(item => item.contents.some(text => (text.value || text).includes(type))),
    `ECS callback hover for ${field} resolves ${type}`
  );
  const diagnostics = () => vscode.languages.getDiagnostics(source.uri);
  const mismatch = items => items.some(item => String(item.code?.value ?? item.code) === "TL1100" &&
    item.message.includes("boolean") && item.message.includes("+"));
  await hover("coordinate", "number");
  await hover("value", "unknown");
  await replace(provider, original.replace('coordinate = "number"', 'coordinate = "boolean"'));
  try {
    await hover("coordinate", "boolean");
    await eventually(diagnostics, mismatch, "edited ECS field rejects the original numeric operation");
  } finally {
    await replace(provider, original);
  }
  await eventually(diagnostics, items => !mismatch(items), "restored ECS literal label clears the diagnostic");
  await hover("coordinate", "number");
  assert.equal(fs.readFileSync(providerPath, "utf8"), original, "ECS schema overlay modified disk");
  console.log("REAL_ADOPTED_ECS_MIXED literal and computed fields stay precise across unsaved module edits");
}

async function verifyEcsSchemaAliases(root) {
  const typesPath = path.join(root, "src/ecs-schema-types.tua");
  const schemaPath = path.join(root, "src/ecs-schema-definition.luau");
  const consumerPath = path.join(root, "src/ecs-schema-consumer.tua");
  const typeSource = "export type Motion = { dx: number }\nreturn {}\n";
  fs.writeFileSync(typesPath, typeSource);
  fs.writeFileSync(schemaPath, `local Types = require("./ecs-schema-types")
type Detail = { health: number }
type Actor = { current: Detail }
local constructor = ECS.component
return constructor("🧪Body", { actor = "Actor", motion = "Types.Motion" })
`);
  fs.writeFileSync(consumerPath, `local Body = require("./ecs-schema-definition")
local world = ECS.world()
world:query({ Body }):each(function(_, body)
  print(body.actor.current.health, body.motion.dx + 1)
end)
`);
  const types = await vscode.workspace.openTextDocument(typesPath);
  const schema = await vscode.workspace.openTextDocument(schemaPath);
  const consumer = await vscode.workspace.openTextDocument(consumerPath);
  await vscode.window.showTextDocument(schema);

  const slot = position(schema, '"Types.Motion"', '"Types.Mo');
  await eventually(() => vscode.commands.executeCommand("vscode.executeDefinitionProvider", schema.uri, slot),
    result => result?.some(location => {
      const target = location.targetUri || location.uri;
      const range = location.targetSelectionRange || location.range;
      return target?.toString() === types.uri.toString() && types.getText(range) === "Motion";
    }), "ECS literal schema type definition opens the authored alias name");
  await eventually(() => vscode.commands.executeCommand("vscode.executeReferenceProvider", schema.uri, slot),
    result => result?.some(location => location.uri.toString() === types.uri.toString() &&
      types.getText(location.range) === "Motion"), "the installed references include the provider declaration");

  const member = position(consumer, "body.motion.dx", "body.motion.d");
  const hover = type => eventually(() => vscode.commands.executeCommand("vscode.executeHoverProvider", consumer.uri, member),
    result => result?.some(item => item.contents.some(text => (text.value || text).includes(`dx: ${type}`))),
    `unannotated ECS callback field dx is ${type}`);
  const diagnostics = () => vscode.languages.getDiagnostics(consumer.uri);
  const mismatch = items => items.some(item => String(item.code?.value ?? item.code) === "TL1100" &&
    item.message.includes("boolean") && item.message.includes("+"));
  await vscode.window.showTextDocument(consumer);
  await hover("number");
  await replace(types, typeSource.replace("number", "boolean"));
  try {
    await hover("boolean");
    await eventually(diagnostics, mismatch, "changing the imported schema alias invalidates the unchanged callback");
  } finally {
    await replace(types, typeSource);
  }
  await hover("number");
  await eventually(diagnostics, items => !mismatch(items), "restoring the schema alias clears the error");
  assert.equal(fs.readFileSync(typesPath, "utf8"), typeSource, "the schema alias replay modified disk");
  console.log("REAL_ADOPTED_ECS_ALIAS checked schema navigation, references and unsaved callback propagation passed");
}

async function verifyAdoptedGraphs(main, root) {
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  assert(port, "the adopted installed host must expose its local test CDP port");
  const components = await vscode.workspace.openTextDocument(path.join(root, "src/components.luau"));
  const events = await vscode.workspace.openTextDocument(path.join(root, "src/events.luau"));
  const originalMain = main.getText();
  async function view(command, title, target, validate, selector = "#detail .detail-header button", document = main) {
    await vscode.window.showTextDocument(document, { preview: false });
    await vscode.commands.executeCommand(command, target);
    return await renderedView(title, validate, selector);
  }
  async function renderedView(title, validate, selector) {
    return await waitFor(async () => {
      const result = await previewContext(port, title);
      try {
        const facts = await result.browser.evaluate(`({
          text: document.body.textContent,
          insights: document.getElementById("insight-count")?.textContent,
          payload: document.querySelector(".inspector-head code")?.textContent,
          fps: document.querySelector(".fps-value")?.textContent,
          source: !!document.querySelector(${JSON.stringify(selector)})
        })`, result.context);
        if (validate(facts)) return result;
      } catch (error) {
        // VS Code can replace the webview between finding its title and
        // reading the checked facts. Acquire the current context on retry.
        if (error.message !== "Cannot find context with specified id") {
          result.browser.dispose();
          throw error;
        }
      }
      result.browser.dispose();
    }, "actual adopted " + title, 15000);
  }
  const sourceAction = async ({ browser, context }, expected, needle, selector = "#detail .detail-header button") => {
    try {
      const line = position(expected, needle, "").line;
      await browser.evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`, context);
      await waitFor(() => {
        // Opening a source beside a webview may leave the webview focused.
        return vscode.window.visibleTextEditors.some(editor =>
          editor.document.uri.toString() === expected.uri.toString() && editor.selection.active.line === line);
      }, "graph source navigation to " + expected.fileName, 10000);
    } finally {
      browser.dispose();
    }
  };
  const ecs = await view("tua.showEcsExplorer", "ECS Explorer",
    { focusUri: main.uri.toString(), componentName: "Position" },
    facts => facts.source && facts.text.includes("Position") && facts.text.includes("system") && facts.text.includes("x"));
  await sourceAction(ecs, components, "local Position");
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => result.some(item => String(item.code?.value ?? item.code) === "TL5007"),
    "checked pool lifecycle warning");
  const pool = await view("tua.showObjectPoolExplorer", "Object Pool Explorer", { uri: main.uri.toString(), name: "bullets" },
    facts => facts.source && facts.text.includes("bullets") && facts.text.includes("acquire") &&
      facts.text.includes("active: boolean") && facts.insights === "1");
  // With an unreleased acquisition the default mode intentionally opens
  // Insights. Switch to the authored pool declaration before testing its
  // distinct Source action (the insight action navigates the acquisition).
  await pool.browser.evaluate(`document.querySelector('[data-mode="pools"]').click()`, pool.context);
  await waitFor(() => pool.browser.evaluate(
    'document.querySelector("#detail .detail-title")?.textContent === "bullets"', pool.context),
    "selected authored bullets declaration");
  await sourceAction(pool, main, "local bullets");
  await replace(main, originalMain + "bullets:release(bullet)\n");
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => !result.some(item => String(item.code?.value ?? item.code) === "TL5007"),
    "unsaved pool lifecycle cleanup");
  const changed = await view("tua.showObjectPoolExplorer", "Object Pool Explorer", { uri: main.uri.toString(), name: "bullets" },
    facts => facts.source && facts.text.includes("release") && facts.insights === "0");
  changed.browser.dispose();
  await replace(main, originalMain);
  assert.equal(fs.readFileSync(main.uri.fsPath, "utf8"), originalMain, "graph overlay modified disk");

  const signalEmitter = ".call-row.role-emit";
  const showSignal = type => view("tua.showSignalGraph", "Signal Graph", { eventName: "enemy.hit" },
    facts => facts.source && facts.payload?.includes(": " + type) && facts.text.includes("events.luau"), signalEmitter);
  const signal = await showSignal("number");
  await sourceAction(signal, events, "Events:emit", signalEmitter);
  const originalEvents = events.getText();
  await replace(events, originalEvents.replace(", 3)", ", true)"));
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => result.some(item => String(item.code?.value ?? item.code) === "TL1100" &&
      item.message.includes("boolean") && item.message.includes("number")),
    "unannotated Signal callback observes the unsaved emitter type");
  const changedSignal = await showSignal("boolean");
  changedSignal.browser.dispose();
  await replace(events, originalEvents);
  const restoredSignal = await showSignal("number");
  restoredSignal.browser.dispose();
  assert.equal(fs.readFileSync(events.uri.fsPath, "utf8"), originalEvents, "Signal overlay modified disk");

  const moduleGraph = await view("tua.showModuleGraph", "Module Graph", undefined,
    facts => facts.source && facts.text.includes("events.luau"), ".module-node.selected");
  await moduleGraph.browser.evaluate(`Array.from(document.querySelectorAll(".tab"))
    .find(tab => tab.textContent === "Dependencies").click()`, moduleGraph.context);
  const eventImport = await moduleGraph.browser.evaluate(`(() => {
    const rows = Array.from(document.querySelectorAll(".dependency-row"));
    const index = rows.findIndex(row => row.querySelector(".row-title")?.textContent.endsWith("events.luau") &&
      row.classList.contains("resolved"));
    return index < 0 ? null : index + 1;
  })()`, moduleGraph.context);
  assert(eventImport, "Module Graph shows the resolved .tua to .luau import");
  await sourceAction(moduleGraph, main, 'require("./events")', `.rows .dependency-row:nth-child(${eventImport})`);

  const machine = await vscode.workspace.openTextDocument(path.join(root, "src/state_machine.tua"));
  const statePreview = "Tua State Machine Preview";
  const machineSource = 'button[title="Open state-machine declaration"]';
  const state = await view("tua.previewStateMachine", statePreview, undefined,
    facts => facts.source && facts.text.includes("green is initial") && facts.text.includes("warn"), machineSource, machine);
  state.browser.dispose();
  const originalMachine = machine.getText();
  await replace(machine, originalMachine.replace('name = "warn"', 'name = "caution"')
    .replace('"panic" | "warn"', '"panic" | "caution"').replace(":warn(", ":caution("));
  const updatedState = await renderedView(statePreview,
    facts => facts.source && facts.text.includes("caution") && !facts.text.includes("warn"), machineSource);
  await sourceAction(updatedState, machine, "local trafficLight", machineSource);
  await replace(machine, originalMachine);
  assert.equal(fs.readFileSync(machine.uri.fsPath, "utf8"), originalMachine, "state machine overlay modified disk");

  const behavior = await vscode.workspace.openTextDocument(path.join(root, "src/behavior_tree.luau"));
  const behaviorPreview = "Behavior Tree Preview";
  const waitNode = 'button.node[aria-label^="Open Wait "]';
  const tree = await view("tua.previewBehaviorTree", behaviorPreview, undefined,
    facts => facts.source && facts.text.includes("Condition") && facts.text.includes("Action"), waitNode, behavior);
  tree.browser.dispose();
  const originalBehavior = behavior.getText();
  await replace(behavior, originalBehavior.replace("BehaviorTree.wait(0.25)", "BehaviorTree.invert(BehaviorTree.wait(0.25))"));
  const invertNode = 'button.node[aria-label^="Open Invert "]';
  const changedTree = await renderedView(behaviorPreview,
    facts => facts.source && facts.text.includes("Wait"), invertNode);
  await sourceAction(changedTree, behavior, "BehaviorTree.invert", invertNode);
  await replace(behavior, originalBehavior);
  assert.equal(fs.readFileSync(behavior.uri.fsPath, "utf8"), originalBehavior, "behavior tree overlay modified disk");

  const sprites = await vscode.workspace.openTextDocument(path.join(root, "src/sprites.luau"));
  const spritePreview = "Tua Sprite Preview";
  const frame = ".frame-chip";
  const sprite = await view("tua.previewSprites", spritePreview, undefined,
    facts => facts.source && facts.fps === "8 fps", frame, sprites);
  const scrubbed = await sprite.browser.evaluate(`(() => {
    Array.from(document.querySelectorAll(".animation-tabs button")).find(tab => tab.textContent === "green").click();
    const frames = document.querySelectorAll(".frame-chip");
    frames[4].click();
    return { count: frames.length, selected: frames[4].getAttribute("aria-pressed"),
      cell: frames[4].querySelector("span").textContent, timing: frames[4].querySelector("small").textContent };
  })()`, sprite.context);
  assert.deepEqual(scrubbed, { count: 9, selected: "true", cell: "6,1", timing: "125 ms" });
  sprite.browser.dispose();
  const originalSprites = sprites.getText();
  await replace(sprites, originalSprites.replace(/fps = 8,(\r?\n\s+markers)/u, "fps = 10,$1"));
  const changedSprite = await renderedView(spritePreview, facts => facts.source && facts.fps === "10 fps", frame);
  assert.equal(await changedSprite.browser.evaluate('document.querySelector(".frame-chip small").textContent',
    changedSprite.context), "100 ms");
  changedSprite.browser.dispose();
  await replace(sprites, originalSprites);
  assert.equal(fs.readFileSync(sprites.uri.fsPath, "utf8"), originalSprites, "sprite overlay modified disk");

  const audio = await vscode.workspace.openTextDocument(path.join(root, "src/audio.luau"));
  const cueSource = ".detail .actions button[data-uri]";
  const workbench = await view("tua.showAudioExplorer", "Audio Workbench", undefined,
    facts => facts.source && facts.text.includes("assets/jump.wav") && facts.text.includes("sfx"), cueSource, audio);
  await sourceAction(workbench, audio, "jump =", cueSource);

  const localization = await vscode.workspace.openTextDocument(path.join(root, "src/localization.tua"));
  const locale = await vscode.workspace.openTextDocument(path.join(root, "src/locales/fr.lua"));
  const greeting = 'tr[data-key="menu.greeting"] button';
  const translations = await view("tua.showLocalizationExplorer", "Tua Localization", undefined,
    facts => facts.source && facts.text.includes("2 locales"), greeting, localization);
  await translations.browser.evaluate(`document.querySelector(${JSON.stringify(greeting)}).click()`, translations.context);
  await translations.browser.evaluate(`(() => {
    const language = document.querySelector("#current-locale");
    language.value = "fr";
    language.dispatchEvent(new Event("change"));
    document.querySelector("#preview-panel").open = true;
  })()`, translations.context);
  const frenchEntry = "#details .locale button.text-action";
  await waitFor(() => translations.browser.evaluate(
    'document.querySelector("#sample-preview")?.textContent === "Bonjour, Ada!"',
    translations.context), "French translation sample");
  await sourceAction(translations, locale, "greeting =", frenchEntry);
  console.log("REAL_ADOPTED_GRAPH_PREVIEWS ECS, pool, Signal and module facts, source actions and unsaved refresh passed");
  console.log("REAL_ADOPTED_GAME_PREVIEWS State Machine and Behavior Tree source actions and unsaved refresh passed");
  console.log("REAL_ADOPTED_ASSET_PREVIEWS Sprite scrubbing and authored FPS, Audio Workbench cues and Localization catalog navigation passed");
}

async function run() {
  const extension = vscode.extensions.getExtension("SolenodonteLabs.tua");
  assert(extension);
  assert.equal(fs.realpathSync(extension.extensionPath), fs.realpathSync(process.env.TUA_EXPECTED_EXTENSION_PATH));
  console.log(`REAL_ADOPTED_HOST ${process.platform}/${process.arch}`);
  await extension.activate();
  const root = vscode.workspace.workspaceFolders[0].uri.fsPath;
  const main = await vscode.workspace.openTextDocument(path.join(root, "src/main.tua"));
  const provider = await vscode.workspace.openTextDocument(path.join(root, "src/factory.luau"));
  assert.equal(main.languageId, "tua");
  assert.equal(provider.languageId, "tua");
  await vscode.window.showTextDocument(main);
  const completion = (doc, pos) => vscode.commands.executeCommand("vscode.executeCompletionItemProvider", doc.uri, pos, ".");
  const valuePosition = position(main, "value.score", "value.");
  await eventually(() => completion(main, valuePosition), result => result?.items?.some(item => label(item) === "score"), "native member completion");
  const bodyPosition = position(main, "position.x", "position.");
  await eventually(() => completion(main, bodyPosition), result => {
    const labels = result?.items?.map(label) || [];
    return labels.includes("x") && labels.includes("y") && !labels.includes("speed");
  }, "unannotated ECS callback completion");
  const velocityPosition = position(main, "velocity.speed", "velocity.");
  await eventually(() => completion(main, velocityPosition), result => {
    const labels = result?.items?.map(label) || [];
    return labels.includes("speed") && !labels.includes("x") && !labels.includes("y");
  }, "heterogeneous ECS callback keeps velocity fields separate");
  const definitions = await eventually(
    () => vscode.commands.executeCommand("vscode.executeDefinitionProvider", main.uri, position(main, "Factory.create", "Factory.cr")),
    result => result?.some(location => (location.targetUri || location.uri)?.fsPath.endsWith("factory.luau")),
    "mixed-suffix definition"
  );
  assert(definitions.length > 0);
  await eventually(async () => {
    const targets = await vscode.commands.executeCommand("vscode.executeImplementationProvider", main.uri,
      position(main, "Factory.create", "Factory.cr"));
    return targets?.map(target => ({ uri: (target.targetUri || target.uri)?.toString(),
      range: target.targetSelectionRange || target.range }));
  }, targets => targets?.some(target => target.uri === provider.uri.toString() &&
    provider.getText(target.range) === "create"), "Go to Implementation follows the imported checked function body");
  const original = provider.getText();
  await replace(provider, original.replace("score = 4", 'score = "changed"'));
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => result.some(item => String(item.code?.value ?? item.code) === "TL1100" && item.severity === vscode.DiagnosticSeverity.Error),
    "native unsaved dependency type change");
  await replace(provider, original);
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => !result.some(item => String(item.code?.value ?? item.code) === "TL1100" && item.severity === vscode.DiagnosticSeverity.Error),
    "native restored dependency");
  assert.equal(fs.readFileSync(provider.uri.fsPath, "utf8"), original, "overlay modified disk");
  await replace(provider, original.replace("score = 4", "score=4"));
  await eventually(() => vscode.commands.executeCommand("vscode.executeFormatDocumentProvider", provider.uri, { tabSize: 2, insertSpaces: true }),
    result => result?.length > 0, "upstream syntax formatting under .luau");
  await replace(provider, original);
  await verifyDialoguePreview(main.uri.fsPath);
  await verifyStore(main, root);
  await verifySignalPatternSignatures(root);
  await verifyLuaCatsInterop(root);
  await verifyGeneratedData(root);
  await verifyReadonlyBorrowing(root);
  await verifyStateMachineCallbackSnippet(root);
  await verifyAdoptedGraphs(main, root);
  await verifyPartialEcsSchema(root);
  await verifyEcsSchemaAliases(root);
  await verifyAssetInventory(root);
  await verifyLoveReturnPack(root);
  await verifyShaderUniforms(root);
  await verifyStoreSave(root);
  await verifyLooseLuauEditing(root);
  await verifyUntitledLuauEditing();
  if (fs.existsSync(path.join(root, "runtime-proof/tua.toml"))) await verifyNativeRun(root);
  console.log("Installed VSIX native .tua/.luau completion, ECS context, definitions, overlay diagnostics and format passed");
}
module.exports = { run };
