"use strict";

const assert = require("assert/strict");
const fs = require("node:fs");
const path = require("path");
const vscode = require("vscode");
const { previewContext, verifyGraphPreviews } = require("./graph-previews");

const { verifyShaderGraph } = require("./shader-graph");
const { verifySourceFormatting } = require("./source-formatting");
const { verifyDialogueFormatting } = require("./dialogue-formatting");
const { verifyDialogueAuthoring } = require("./dialogue-authoring");
const { verifyDialoguePreview } = require("./dialogue-preview");

const fixtures = Object.fromEntries(Object.entries(JSON.parse(process.env.TUA_REAL_SERVER_FIXTURES))
  .map(([name, file]) => [name, vscode.Uri.file(file).fsPath]));

async function run() {
  const extension = vscode.extensions.getExtension("SolenodonteLabs.tua");
  assert(extension, "the Tua extension should be available in the extension host");

  await extension.activate();
  await waitForServer();
  const selectedSuite = process.env.TUA_REAL_SERVER_SUITE || "all";
  if (selectedSuite === "game-console-benchmark") return require("./game-console-benchmark").verifyConsoleBenchmark(fixtures.mainPath);
  if (selectedSuite === "game-console-capture") return require("./game-console-capture").verifyConsoleCapture(fixtures.mainPath);
  if (selectedSuite === "game-console-accessibility") return require("./game-console-accessibility").verifyConsoleAccessibility(fixtures.mainPath);
  if (selectedSuite === "game-console-print") return require("./game-console-print").verifyPrintSources(fixtures.mainPath);
  if (selectedSuite === "game-console") return require("./game-console").verifyGameConsole(fixtures.mainPath);
  if (selectedSuite === "game-console-files") return require("./game-console-files").verifySavedConsole(fixtures.mainPath);
  if (selectedSuite === "dialogue-workflow") return require("./dialogue-workflow").verifyDialogueWorkflow(fixtures.mainPath);
  if (selectedSuite === "dialogue-localization") return require("./dialogue-localization").verifyDialogueLocalization(fixtures.mainPath);
  if (selectedSuite === "dialogue-playtest") return require("./dialogue-playtest").verifyDialoguePlaytest(fixtures.mainPath);
  if (selectedSuite === "dialogue-project") return require("./dialogue-project").verifyDialogueProject(fixtures.mainPath);
  if (selectedSuite === "dialogue-graph-edit") return require("./dialogue-graph-edit").verifyDialogueGraphEdit(fixtures.mainPath);
  if (selectedSuite === "dialogue-voice-authoring") return require("./dialogue-voice-authoring").verifyDialogueVoiceAuthoring(fixtures.mainPath);
  if (selectedSuite === "dialogue-cast-authoring") return require("./dialogue-cast-authoring").verifyDialogueCastAuthoring(fixtures.mainPath);
  if (selectedSuite === "dialogue-entry-authoring") return require("./dialogue-entry-authoring").verifyDialogueEntryAuthoring(fixtures.mainPath);
  if (selectedSuite === "dialogue-control-authoring") return require("./dialogue-control-authoring").verifyDialogueControlAuthoring(fixtures.mainPath);
  if (selectedSuite === "dialogue-setup") return require("./dialogue-setup").verifyDialogueSetup(fixtures.mainPath);
  if (selectedSuite === "dialogue-authoring") return verifyDialogueAuthoring(fixtures.mainPath);
  if (selectedSuite === "dialogue-reader") return verifyDialoguePreview(fixtures.mainPath);
  if (selectedSuite === "shader-stages") return require("./shader-stages")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-rewire") return require("./shader-rewire")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-organization") return require("./shader-organization")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-discovery") return require("./shader-discovery")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-validation") return require("./shader-validation")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-typing") return require("./shader-typing")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-notes") return require("./shader-notes")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-find") return require("./shader-find")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-preview") return require("./shader-preview")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-qualify") return require("./shader-qualify")(fixtures, require("./shader-graph"));
  if (selectedSuite === "shader-authoring") return require("./shader-astronaut")(fixtures, require("./shader-graph"));
  assert(["all", "source-formatting", "dialogue-preview", "dialogue-formatting", "shader-graph", "intelligence"].includes(selectedSuite), "unsupported real-server suite");
  if (selectedSuite === "all" || selectedSuite === "shader-graph") await verifyShaderGraph(fixtures);
  if (selectedSuite === "shader-graph") return;
  if (selectedSuite === "all" || selectedSuite === "source-formatting") {
    await verifySourceFormatting(fixtures.mainPath);
  }
  if (selectedSuite === "source-formatting") return;
  if (selectedSuite === "dialogue-preview" || selectedSuite === "dialogue-formatting") {
    await verifyDialogueFormatting(fixtures.mainPath);
    if (selectedSuite === "dialogue-formatting") return;
    await verifyDialogueAuthoring(fixtures.mainPath);
    await verifyDialoguePreview(fixtures.mainPath);
    if (selectedSuite === "dialogue-preview") return;
  }
  await testHoverActionAvailability(fixtures);

  const missingDraw = diagnostic => diagnostic.code === "TL1100" && /\bdraw\b/u.test(diagnostic.message);
  const protocolStubDocument = await vscode.workspace.openTextDocument(fixtures.protocolStubsPath);
  await vscode.window.showTextDocument(protocolStubDocument, { preview: false });
  await retry(
    () => vscode.languages.getDiagnostics(protocolStubDocument.uri),
    (diagnostics) => diagnostics.some(missingDraw),
    "missing method of the imported record",
  );
  const protocolStubActions = await vscode.commands.executeCommand(
    "vscode.executeCodeActionProvider",
    protocolStubDocument.uri,
    new vscode.Range(
      new vscode.Position(0, 0),
      protocolStubDocument.positionAt(protocolStubDocument.getText().length),
    ),
    vscode.CodeActionKind.QuickFix.value,
  );
  const protocolStubAction = (protocolStubActions || []).find(
    (action) => action.title === "Implement missing record methods",
  );
  assert(protocolStubAction?.edit, "the installed extension should offer the record method quick fix");
  assert(await vscode.workspace.applyEdit(protocolStubAction.edit));
  await retry(
    () => vscode.languages.getDiagnostics(protocolStubDocument.uri),
    (diagnostics) => !diagnostics.some(missingDraw),
    "record method stub edit to clear the missing-method diagnostic",
  );
  assert.match(protocolStubDocument.getText(), /error\("TODO: implement Actor\.draw"\)/);

  const document = await vscode.workspace.openTextDocument(fixtures.mainPath);
  await vscode.window.showTextDocument(document, { preview: false });
  assert.equal(document.languageId, "tua");

  const completionEvidence = {
    tua: await expectCompletion(document, "player.health", "player.", "health"),
    lua: await expectCompletion(document, "string.upper", "string.", "upper"),
    love: await expectCompletion(
      document,
      "love.graphics.getWidth",
      "love.graphics.",
      "getWidth",
    ),
    genericAlias: await expectCompletion(document, "score.value", "score.", "value"),
    protocol: await expectCompletion(document, "value:update(dt)", "value:up", "update"),
  };

  const headerCompletionDocument = await vscode.workspace.openTextDocument(
    fixtures.headerCompletionPath,
  );
  await vscode.window.showTextDocument(headerCompletionDocument, { preview: false });
  const genericArgumentCompletion = await expectCompletion(
    headerCompletionDocument,
    "Contracts.Box<Contracts.Updatable>",
    "Contracts.Box<Contracts.Up",
    "Updatable",
  );
  const qualifiedTypeCompletion = await expectCompletion(
    headerCompletionDocument,
    "type MethodOwner = Contracts.Updatable",
    "type MethodOwner = Contracts.Up",
    "Updatable",
  );

  const genericFieldPosition = positionAfter(document, "score.value", "score.");
  const genericFieldHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        genericFieldPosition,
      ),
    (result) => hoverText(result).includes("number"),
    "generic alias instantiated field hover",
  );
  assert.match(hoverText(genericFieldHover), /number/);

  const importedGenericPosition = positionAfter(
    document,
    'Generic.identity("ready")',
    "Generic.ident",
  );
  const importedGenericHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        importedGenericPosition,
      ),
    (result) => /identity: <T>\(T\) -> T/.test(hoverText(result)),
    "imported generic function hover",
  );
  assert.match(hoverText(importedGenericHover), /identity: <T>\(T\) -> T/);

  const importedGenericDefinitionPosition = positionAfter(
    document,
    'Generic.identity("ready")',
    "Generic.ident",
  );
  const importedGenericDefinition = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeDefinitionProvider",
        document.uri,
        importedGenericDefinitionPosition,
      ),
    (result) =>
      Array.isArray(result) &&
      result.some((location) => locationPath(location) === fixtures.genericPath),
    "imported generic function definition",
  );
  const genericFunctionLocation = importedGenericDefinition.find(
    (location) => locationPath(location) === fixtures.genericPath,
  );
  const genericFunctionDocument = await vscode.workspace.openTextDocument(fixtures.genericPath);
  const genericFunctionDeclarationOffset = genericFunctionDocument
    .getText()
    .indexOf("function identity<T>");
  assert(genericFunctionDeclarationOffset >= 0);
  assert.equal(genericFunctionDocument.getText(genericFunctionLocation.range), "identity");
  const exportedValue = positionAfter(genericFunctionDocument, "{ identity = identity }", "{ identity = ");
  const originalFunctionDefinition = await retry(
    () => vscode.commands.executeCommand(
      "vscode.executeDefinitionProvider", genericFunctionDocument.uri, exportedValue,
    ),
    (result) => result?.some((location) => locationPath(location) === fixtures.genericPath),
    "the public export's function definition",
  );
  assert.equal(
    originalFunctionDefinition.find((location) => locationPath(location) === fixtures.genericPath).range.start.line,
    genericFunctionDocument.positionAt(genericFunctionDeclarationOffset).line,
    "the public generic function export should resolve to its declaration",
  );

  const importedGenericSignaturePosition = positionAfter(
    document,
    'Generic.identity("ready")',
    'Generic.identity("ready"',
  );
  const importedGenericSignature = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeSignatureHelpProvider",
        document.uri,
        importedGenericSignaturePosition,
        "(",
      ),
    (result) => result?.signatures?.length > 0,
    "imported generic function signature help",
  );
  assert.match(
    importedGenericSignature.signatures[0].label,
    /\(value: string\) -> string/,
  );
  const importedGenericResultPosition = positionAfter(
    document,
    "generic_text = generic_text",
    "generic_text = ",
  );
  const importedGenericResultHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        importedGenericResultPosition,
      ),
    (result) => hoverText(result).includes("string"),
    "imported generic call result hover",
  );
  assert.match(hoverText(importedGenericResultHover), /generic_text: string/);

  const importedBoxHoverPosition = positionAfter(
    document,
    "local imported_box = BoxModule.Box.new(42)",
    "local imported_box",
  );
  const importedBoxHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        importedBoxHoverPosition,
      ),
    (result) => /BoxInstance<number>/.test(hoverText(result)),
    "imported generic record constructor result hover",
  );
  assert.match(hoverText(importedBoxHover), /BoxInstance<number>/);

  const importedBoxAliasPosition = positionAfter(
    document,
    "typed_box: BoxModule.BoxInstance<number>",
    "typed_box: BoxModule.",
  );
  const importedBoxAliasHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        importedBoxAliasPosition,
      ),
    (result) => /BoxInstance(?:<T>)?/.test(hoverText(result)),
    "imported generic instance alias hover",
  );
  assert.match(hoverText(importedBoxAliasHover), /BoxInstance/);

  const importedBoxValueHoverPosition = positionAfter(
    document,
    "typed_box: BoxModule.BoxInstance<number>",
    "typed_box",
  );
  const importedBoxValueHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        importedBoxValueHoverPosition,
      ),
    (result) => hoverText(result).includes("number"),
    "imported generic instance value hover",
  );
  assert.match(hoverText(importedBoxValueHover), /number/);

  const importedBoxFieldPosition = positionAfter(
    document,
    "typed_box.value",
    "typed_box.",
  );
  const importedBoxFieldHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        importedBoxFieldPosition,
      ),
    (result) => hoverText(result).includes("number"),
    "imported generic record field hover",
  );
  assert.match(hoverText(importedBoxFieldHover), /value: number/);

  const importedBoxCompletionPosition = positionAfter(
    document,
    "typed_box:get()",
    "typed_box:",
  );
  const importedBoxCompletion = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeCompletionItemProvider",
        document.uri,
        importedBoxCompletionPosition,
        ":",
      ),
    (result) =>
      (result?.items || []).some(
        (item) =>
          (typeof item.label === "string" ? item.label : item.label.label) === "get",
      ),
    "imported generic record member completion",
  );
  const importedBoxGetCompletion = importedBoxCompletion.items.find(
    (item) => (typeof item.label === "string" ? item.label : item.label.label) === "get",
  );
  assert.ok(importedBoxGetCompletion, "the instantiated get member should be offered");

  const importedBoxSignaturePosition = positionAfter(
    document,
    "typed_box:get()",
    "typed_box:get(",
  );
  const importedBoxSignature = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeSignatureHelpProvider",
        document.uri,
        importedBoxSignaturePosition,
        "(",
      ),
    (result) => result?.signatures?.length > 0,
    "imported generic record method signature help",
  );
  assert.match(importedBoxSignature.signatures[0].label, /\(\) -> number/);

  const importedBoxMethodDefinitionPosition = positionAfter(
    document,
    "typed_box:get()",
    "typed_box:",
  );
  const importedBoxMethodDefinition = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeDefinitionProvider",
        document.uri,
        importedBoxMethodDefinitionPosition,
      ),
    (result) =>
      Array.isArray(result) &&
      result.some((location) => locationPath(location) === fixtures.genericClassPath),
    "imported generic record method definition",
  );
  assert(
    importedBoxMethodDefinition.some(
      (location) => locationPath(location) === fixtures.genericClassPath,
    ),
    "the imported generic record method should navigate to its declaration",
  );

  const importedBoxConstructorSignaturePosition = positionAfter(
    document,
    "BoxModule.Box.new(42)",
    "BoxModule.Box.new(42",
  );
  const importedBoxConstructorSignature = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeSignatureHelpProvider",
        document.uri,
        importedBoxConstructorSignaturePosition,
        "(",
      ),
    (result) => result?.signatures?.length > 0,
    "imported generic record constructor signature help",
  );
  assert.match(importedBoxConstructorSignature.signatures[0].label, /value: number/);
  assert.match(importedBoxConstructorSignature.signatures[0].label, /BoxInstance<number>/);

  const specializedParentHoverPosition = positionAfter(
    document,
    "local specialized_box = BoxModule.NumberBox.new(42)",
    "local specialized_box",
  );
  const specializedParentHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        specializedParentHoverPosition,
      ),
    (result) => /NumberBox/.test(hoverText(result)),
    "concrete generic record hover",
  );
  assert.match(hoverText(specializedParentHover), /NumberBox/);

  const specializedParentFieldHoverPosition = positionAfter(
    document,
    "typed_specialized_box.value",
    "typed_specialized_box.",
  );
  const specializedParentFieldHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        specializedParentFieldHoverPosition,
      ),
    (result) => /number/.test(hoverText(result)),
    "concrete generic record field hover",
  );
  assert.match(hoverText(specializedParentFieldHover), /value: number/);

  const specializedParentCompletionPosition = positionAfter(
    document,
    "typed_specialized_box:get()",
    "typed_specialized_box:",
  );
  const specializedParentCompletion = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeCompletionItemProvider",
        document.uri,
        specializedParentCompletionPosition,
        ":",
      ),
    (result) =>
      (result?.items || []).some(
        (item) =>
          (typeof item.label === "string" ? item.label : item.label.label) === "get",
      ),
    "concrete generic record method completion",
  );
  const specializedParentGetCompletion = specializedParentCompletion.items.find(
    (item) => (typeof item.label === "string" ? item.label : item.label.label) === "get",
  );
  assert.ok(specializedParentGetCompletion, "the specialized method should complete");

  const specializedParentSignaturePosition = positionAfter(
    document,
    "typed_specialized_box:get()",
    "typed_specialized_box:get(",
  );
  const specializedParentSignature = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeSignatureHelpProvider",
        document.uri,
        specializedParentSignaturePosition,
        "(",
      ),
    (result) => result?.signatures?.length > 0,
    "concrete generic record method signature",
  );
  assert.match(specializedParentSignature.signatures[0].label, /\(\) -> number/);

  const genericTypePosition = positionAfter(document, "Box<number>", "Box");
  const genericDefinitions = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeDefinitionProvider",
        document.uri,
        genericTypePosition,
      ),
    (result) =>
      Array.isArray(result) &&
      result.some((location) => location.uri.fsPath === fixtures.contractsPath),
    "imported generic alias definition",
  );
  assert(genericDefinitions.some((location) => location.uri.fsPath === fixtures.contractsPath));

  const genericDocument = await vscode.workspace.openTextDocument(fixtures.genericPath);
  const genericBinderPosition = positionAfter(
    genericDocument,
    "identity<T>(value: T): T",
    "identity<",
  );
  const genericParameterTypePosition = positionAfter(
    genericDocument,
    "identity<T>(value: T): T",
    "identity<T>(value: ",
  );
  const genericBinderDefinition = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeDefinitionProvider",
        genericDocument.uri,
        genericParameterTypePosition,
      ),
    (result) => Array.isArray(result) && result.length > 0,
    "generic function binder definition",
  );
  assert.equal(genericBinderDefinition[0].uri.fsPath, fixtures.genericPath);
  assert.equal(
    genericBinderDefinition[0].range.start.line,
    genericDocument.positionAt(
      genericDocument.getText().indexOf("identity<T>") + "identity<".length,
    ).line,
  );

  const genericBinderReferences = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeReferenceProvider",
        genericDocument.uri,
        genericBinderPosition,
      ),
    (result) => Array.isArray(result) && result.length >= 3,
    "generic function binder references",
  );
  assert(
    genericBinderReferences.length >= 3,
    "the binder, parameter, and return type should be references",
  );

  const genericBinderRename = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeDocumentRenameProvider",
        genericDocument.uri,
        genericParameterTypePosition,
        "Item",
      ),
    (result) =>
      result &&
      typeof result.entries === "function" &&
      result.entries().some(([uri]) => uri.fsPath === fixtures.genericPath),
    "generic function binder rename",
  );
  const genericBinderRenameEntry = genericBinderRename
    .entries()
    .find(([uri]) => uri.fsPath === fixtures.genericPath);
  assert.equal(
    genericBinderRenameEntry[1].length,
    3,
    "renaming T should update its binder, parameter type, and return type",
  );

  const protocolPosition = positionAfter(document, "value:update(dt)", "value:");
  const protocolHover = await retry(
    () => vscode.commands.executeCommand("vscode.executeHoverProvider", document.uri, protocolPosition),
    (result) => hoverText(result).includes("advances the actor by one frame"),
    "imported protocol method hover documentation",
  );
  assert.match(hoverText(protocolHover), /update: \(Updatable, number\) -> \(\)/);
  assert.match(hoverText(protocolHover), /advances the actor by one frame/);

  const cyclicProtocolDocument = await vscode.workspace.openTextDocument(
    fixtures.cyclicProtocolUsePath,
  );
  await vscode.window.showTextDocument(cyclicProtocolDocument, { preview: false });
  const cyclicProtocolParameterPosition = positionAfter(
    cyclicProtocolDocument,
    "value:g(paired)",
    "val",
  );
  const cyclicProtocolParameterHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        cyclicProtocolDocument.uri,
        cyclicProtocolParameterPosition,
      ),
    (result) => hoverText(result).includes("value: B"),
    "cyclic imported protocol parameter hover",
  );
  assert.match(hoverText(cyclicProtocolParameterHover), /value: B/);

  const cyclicProtocolReturnHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        cyclicProtocolDocument.uri,
        positionAfter(cyclicProtocolDocument, "local target: B = a:next()", "local "),
      ),
    (result) => hoverText(result).includes("target: B"),
    "recursive protocol method return hover",
  );
  assert.match(hoverText(cyclicProtocolReturnHover), /target: B/);

  const cyclicProtocolReturnCompletionPosition = positionAfter(
    cyclicProtocolDocument,
    "target:previous()",
    "target:",
  );
  const cyclicProtocolReturnCompletion = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeCompletionItemProvider",
        cyclicProtocolDocument.uri,
        cyclicProtocolReturnCompletionPosition,
        ":",
      ),
    (result) => completionLabels(result).includes("previous"),
    "member completion on a recursively returned protocol",
  );
  assert(completionLabels(cyclicProtocolReturnCompletion).includes("previous"));

  const cyclicProtocolCompletionPosition = positionAfter(
    cyclicProtocolDocument,
    "value:g(paired)",
    "value:",
  );
  const cyclicProtocolCompletion = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeCompletionItemProvider",
        cyclicProtocolDocument.uri,
        cyclicProtocolCompletionPosition,
        ":",
      ),
    (result) => completionLabels(result).includes("g"),
    "method completion through a recursive imported protocol",
  );
  assert(completionLabels(cyclicProtocolCompletion).includes("g"));

  const cyclicProtocolMethodPosition = positionAfter(
    cyclicProtocolDocument,
    "value:g(paired)",
    "value:",
  );
  const cyclicProtocolMethodHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        cyclicProtocolDocument.uri,
        cyclicProtocolMethodPosition,
      ),
    (result) => (result || []).length > 0,
    "recursive imported protocol method hover",
  );
  assert.match(hoverText(cyclicProtocolMethodHover), /g: \(B, A\) -> \(\)/);
  assert.deepEqual(
    vscode.languages
      .getDiagnostics(cyclicProtocolDocument.uri)
      .filter((diagnostic) => diagnostic.severity === vscode.DiagnosticSeverity.Error)
      .map((diagnostic) => `${diagnostic.code}: ${diagnostic.message}`),
    [],
    "mutually recursive protocol signatures should not produce false errors in VS Code",
  );

  const protocolDefinitions = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeDefinitionProvider",
        document.uri,
        protocolPosition,
      ),
    (result) => Array.isArray(result) && result.some((location) => location.uri.fsPath === fixtures.contractsPath),
    "imported protocol method definition",
  );
  assert(protocolDefinitions.some((location) => location.uri.fsPath === fixtures.contractsPath));

  const contractsDocument = await vscode.workspace.openTextDocument(fixtures.contractsPath);
  const originalContractsSource = contractsDocument.getText();
  const nullableContractsSource = originalContractsSource.replace(
    "value: T }",
    "value: T | nil }",
  );
  assert.notEqual(nullableContractsSource, originalContractsSource);
  const contractEdit = new vscode.WorkspaceEdit();
  contractEdit.replace(
    contractsDocument.uri,
    new vscode.Range(
      contractsDocument.positionAt(0),
      contractsDocument.positionAt(originalContractsSource.length),
    ),
    nullableContractsSource,
  );
  assert(await vscode.workspace.applyEdit(contractEdit));
  assert(contractsDocument.isDirty, "the contract edit should remain unsaved");

  const scoreFieldPosition = positionAfter(document, "score.value", "score.");
  const scoreFieldType = result => /^value: ([^\r\n]+)$/mu.exec(hoverText(result))?.[1] || "";
  const nullableGenericFieldHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        scoreFieldPosition,
      ),
    (result) => /number/.test(scoreFieldType(result)) && /(?:nil|\?)/.test(scoreFieldType(result)),
    "unsaved imported generic alias edit propagation",
  );
  assert.match(scoreFieldType(nullableGenericFieldHover), /number/);
  assert.match(scoreFieldType(nullableGenericFieldHover), /(?:nil|\?)/);

  const restoreContracts = new vscode.WorkspaceEdit();
  restoreContracts.replace(
    contractsDocument.uri,
    new vscode.Range(
      contractsDocument.positionAt(0),
      contractsDocument.positionAt(contractsDocument.getText().length),
    ),
    originalContractsSource,
  );
  assert(await vscode.workspace.applyEdit(restoreContracts));
  const restoredGenericFieldHover = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeHoverProvider",
        document.uri,
        scoreFieldPosition,
      ),
    (result) => scoreFieldType(result) === "number",
    "unsaved imported generic alias edit restoration",
  );
  assert.equal(scoreFieldType(restoredGenericFieldHover), "number");

  const protocolRequirementPosition = positionAfter(
    contractsDocument,
    "update: (self: Updatable, dt: number)",
    "up",
  );
  const protocolImplementations = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeImplementationProvider",
        document.uri,
        protocolPosition,
      ),
    (result) =>
      Array.isArray(result) &&
      result.some((location) => locationPath(location) === fixtures.actorsPath),
    "installed-editor protocol implementation navigation",
  );
  assert(
    protocolImplementations.some((location) => locationPath(location) === fixtures.actorsPath),
    "implementation navigation should reach the imported protocol conformer",
  );

  const protocolRename = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeDocumentRenameProvider",
        contractsDocument.uri,
        protocolRequirementPosition,
        "advance",
      ),
    (result) =>
      result &&
      typeof result.entries === "function" &&
      result.entries().some(([uri]) => uri.fsPath === fixtures.actorsPath),
    "installed-editor protocol rename across files",
  );
  assert(
    protocolRename.entries().some(([uri]) => uri.fsPath === fixtures.actorsPath),
    "renaming a protocol requirement should include its implementation edit",
  );

  const playerUse = positionAfter(document, "player.name", "pla");
  const hover = await retry(
    () => vscode.commands.executeCommand("vscode.executeHoverProvider", document.uri, playerUse),
    (result) => hoverText(result).includes("Player"),
    "Player hover",
  );
  assert.match(hoverText(hover), /Player/);

  const definitions = await retry(
    () =>
      vscode.commands.executeCommand("vscode.executeDefinitionProvider", document.uri, playerUse),
    (result) => Array.isArray(result) && result.length > 0,
    "local definition",
  );
  assert.equal(definitions[0].uri.fsPath, fixtures.mainPath);
  assert.equal(
    definitions[0].range.start.line,
    document.positionAt(document.getText().indexOf("local player: Player")).line,
  );

  const references = await retry(
    () =>
      vscode.commands.executeCommand("vscode.executeReferenceProvider", document.uri, playerUse),
    (result) => Array.isArray(result) && result.length >= 4,
    "local references",
  );

  const signaturePosition = positionAfter(document, "helper.greet(", "helper.greet(");
  const signatures = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeSignatureHelpProvider",
        document.uri,
        signaturePosition,
        "(",
      ),
    (result) => result?.signatures?.length > 0,
    "LuaDoc signature help",
  );
  assert.match(signatures.signatures[0].label, /\(name: string\) -> string/);

  const symbols = await retry(
    () =>
      vscode.commands.executeCommand("vscode.executeDocumentSymbolProvider", document.uri),
    (result) => Array.isArray(result) && result.length > 0,
    "document symbols",
  );
  assert(symbolNames(symbols).includes("Player"));

  const hints = await retry(
    () =>
      vscode.commands.executeCommand(
        "vscode.executeInlayHintProvider",
        document.uri,
        new vscode.Range(0, 0, document.lineCount, 0),
      ),
    (result) => Array.isArray(result) && result.length > 0,
    "inlay hints",
  );

  const formatting = await vscode.commands.executeCommand(
    "vscode.executeFormatDocumentProvider",
    document.uri,
    { insertSpaces: true, tabSize: 2 },
  );
  assert(
    Array.isArray(formatting) && formatting.length > 0,
    "the real server should provide document formatting edits",
  );

  await delay(300);
  const errors = vscode.languages
    .getDiagnostics(document.uri)
    .filter((diagnostic) => diagnostic.severity === vscode.DiagnosticSeverity.Error);
  assert.deepEqual(
    errors.map((diagnostic) => `${diagnostic.code}: ${diagnostic.message}`),
    [],
    "the representative project should have no error diagnostics",
  );

  await vscode.commands.executeCommand("tua.copyCacheStats");
  const cacheStats = JSON.parse(await vscode.env.clipboard.readText());
  assert(cacheStats.parse, "the real server should answer custom cache-stat requests");

  await verifyGraphPreviews(fixtures.graphPath);

  const fontUri = vscode.Uri.file(fixtures.fontPath);
  assert.equal(
    await vscode.commands.executeCommand("tua.assets.preview", { uri: fontUri.toString() }),
    fontUri.toString(),
  );
  const { browser: fontBrowser, context: fontContext } = await previewContext(
    process.env.TUA_REAL_SERVER_CDP_PORT,
    "sniglet.otf font preview",
  );
  try {
    const rendered = await retry(
      () => fontBrowser.evaluate(`({
        status: document.getElementById('status')?.textContent,
        size: getComputedStyle(document.querySelector('.size-18')).fontSize,
        glyphs: document.querySelector('.glyphs')?.textContent
      })`, fontContext),
      (result) => result.status === "Font loaded",
      "valid font to render in the editor preview",
    );
    assert.equal(rendered.size, "18px");
    assert.match(rendered.glyphs, /0123456789/);
  } finally {
    fontBrowser.dispose();
  }
  const originalFont = fs.readFileSync(fixtures.fontPath);
  try {
    fs.writeFileSync(fixtures.fontPath, "invalid font bytes");
    await vscode.commands.executeCommand("tua.assets.preview", { uri: fontUri.toString() });
    await retry(
      () => fontPreviewStatus(process.env.TUA_REAL_SERVER_CDP_PORT),
      (status) => status === "Font could not be rendered",
      "edited invalid font to refresh the existing preview",
    );

    fs.writeFileSync(fixtures.fontPath, originalFont);
    await vscode.commands.executeCommand("tua.assets.preview", { uri: fontUri.toString() });
    await retry(
      () => fontPreviewStatus(process.env.TUA_REAL_SERVER_CDP_PORT),
      (status) => status === "Font loaded",
      "restored font to reload in the existing preview",
    );
  } finally {
    fs.writeFileSync(fixtures.fontPath, originalFont);
  }
  await vscode.commands.executeCommand("workbench.action.closeActiveEditor");

  console.log(
    `REAL_SERVER_EVIDENCE ${JSON.stringify({
      cacheStats: true,
      completions: completionEvidence,
      genericArgumentCompletion,
      qualifiedTypeCompletion,
      definitions: definitions.length,
      diagnostics: errors.length,
      protocolDefinition: protocolDefinitions.some((location) => location.uri.fsPath === fixtures.contractsPath),
      protocolImplementations: protocolImplementations.length,
      protocolRenameFiles: protocolRename.entries().map(([uri]) => path.basename(uri.fsPath)),
      protocolHover: "documented update(dt: number)",
      cyclicProtocolHover: hoverText(cyclicProtocolParameterHover),
      cyclicProtocolMethodCompletion: completionLabels(cyclicProtocolCompletion).includes("g"),
      cyclicProtocolMethodHover: hoverText(cyclicProtocolMethodHover),
      cyclicProtocolReturnHover: hoverText(cyclicProtocolReturnHover),
      cyclicProtocolReturnCompletion: completionLabels(cyclicProtocolReturnCompletion).includes("previous"),
      protocolStubActionApplied: true,
      formattingEdits: formatting.length,
      fontPreview: "sniglet.otf rendered at 18px",
      fontReload: true,
      hover: "Player",
      genericAliasHover: "Box<number>.value: number",
      importedGenericFunctionHover: hoverText(importedGenericHover),
      importedGenericFunctionDefinition: genericFunctionLocation.uri.fsPath,
      importedGenericFunctionSignature: importedGenericSignature.signatures[0].label,
      importedGenericResultHover: hoverText(importedGenericResultHover),
      importedGenericRecordHover: hoverText(importedBoxHover),
      importedGenericRecordAliasHover: hoverText(importedBoxAliasHover),
      importedGenericRecordFieldHover: hoverText(importedBoxFieldHover),
      importedGenericRecordCompletion: importedBoxGetCompletion.detail,
      importedGenericRecordMethodSignature: importedBoxSignature.signatures[0].label,
      importedGenericRecordMethodDefinition: importedBoxMethodDefinition.some(
        (location) => locationPath(location) === fixtures.genericClassPath,
      ),
      importedGenericRecordConstructorSignature:
        importedBoxConstructorSignature.signatures[0].label,
      concreteGenericRecordHover: hoverText(specializedParentHover),
      concreteGenericRecordFieldHover: hoverText(specializedParentFieldHover),
      concreteGenericRecordCompletion: specializedParentGetCompletion.detail,
      concreteGenericRecordSignature: specializedParentSignature.signatures[0].label,
      genericAliasDefinition: genericDefinitions.some(
        (location) => location.uri.fsPath === fixtures.contractsPath,
      ),
      genericBinderDefinition: true,
      genericBinderReferences: genericBinderReferences.length,
      genericBinderRenameEdits: genericBinderRenameEntry[1].length,
      unsavedGenericFieldTypeUpdated: /(?:nil|\?)/.test(scoreFieldType(nullableGenericFieldHover)),
      unsavedGenericFieldTypeRestored: scoreFieldType(restoredGenericFieldHover) === "number",
      inlayHints: hints.length,
      references: references.length,
      server: path.basename(process.env.TUA_REAL_SERVER_PATH),
      signature: signatures.signatures[0].label,
      symbols: symbolNames(symbols),
    })}`,
  );
}

async function testHoverActionAvailability(fixtures) {
  const document = await vscode.workspace.openTextDocument(fixtures.hoverActionsPath);
  await vscode.window.showTextDocument(document, { preview: false });
  const hover = (needle, prefix) => vscode.commands.executeCommand(
    "vscode.executeHoverProvider", document.uri, positionAfter(document, needle, prefix),
  );

  const valid = await retry(
    () => hover("metadata.health", "metadata."),
    (result) => /health.*number/s.test(hoverText(result)),
    "valid table member hover",
  );
  assert.match(hoverText(valid), /command:tua\.hover\.references/);
  assert.match(hoverText(valid), /command:tua\.hover\.implementations/);

  for (const [needle, prefix] of [
    ["metadata.healht", "metadata."],
    ["image:getWidht()", "image:"],
  ]) {
    const result = await hover(needle, prefix);
    assert.doesNotMatch(
      hoverText(result), /command:tua\.hover\.(?:references|implementations)/,
      `${needle} should not advertise navigation with no target`,
    );
  }

  const globalPosition = positionAfter(document, "loadAssets()", "");
  const definitions = await retry(
    () => vscode.commands.executeCommand(
      "vscode.executeDefinitionProvider", document.uri, globalPosition,
    ),
    (result) => result?.some((location) => locationPath(location) === fixtures.hoverGlobalsPath),
    "side-effect global definition",
  );
  assert(definitions.some((location) => locationPath(location) === fixtures.hoverGlobalsPath));
  const globalHover = await vscode.commands.executeCommand(
    "vscode.executeHoverProvider", document.uri, globalPosition,
  );
  assert.match(hoverText(globalHover), /command:tua\.hover\.references/);
}

async function waitForServer() {
  const expectedPath = vscode.Uri.file(process.env.TUA_REAL_SERVER_PATH).fsPath;
  let lastDebugInfo = "";
  await retry(
    async () => {
      await vscode.commands.executeCommand("tua.copyDebugInfo");
      lastDebugInfo = await vscode.env.clipboard.readText();
      return lastDebugInfo;
    },
    (debugInfo) => {
      const actualPath = /^Server path: ([^\r\n]+)/m.exec(debugInfo)?.[1];
      return debugInfo.includes("Server state: running") && actualPath &&
        vscode.Uri.file(actualPath).fsPath === expectedPath &&
        !debugInfo.includes("Last server error:");
    },
    "the staged real server to reach the running state",
    15000,
  ).catch(error => { throw new Error(`${error.message}\n${lastDebugInfo}`); });
}

async function expectCompletion(document, needle, prefix, expectedLabel) {
  const position = positionAfter(document, needle, prefix);
  const observedLabels = new Set();
  let result;

  try {
    result = await retry(
      async () => {
        const completionList = await vscode.commands.executeCommand(
          "vscode.executeCompletionItemProvider",
          document.uri,
          position,
          prefix.endsWith(".") ? "." : undefined,
        );
        for (const label of completionLabels(completionList)) {
          observedLabels.add(label);
        }
        return completionList;
      },
      (completionList) => completionLabels(completionList).includes(expectedLabel),
      `${expectedLabel} completion`,
      15000,
    );
  } catch (error) {
    throw new Error(
      `${error.message} Observed completion labels: ${JSON.stringify([...observedLabels].slice(0, 80))}`,
    );
  }

  assert(completionLabels(result).includes(expectedLabel));
  return expectedLabel;
}

function positionAfter(document, needle, prefix) {
  const source = document.getText();
  const needleOffset = source.indexOf(needle);
  assert(needleOffset >= 0, `fixture should contain ${JSON.stringify(needle)}`);
  return document.positionAt(needleOffset + prefix.length);
}

function completionLabels(result) {
  return (result?.items || []).map((item) =>
    typeof item.label === "string" ? item.label : item.label.label,
  );
}

function hoverText(hovers) {
  return (hovers || [])
    .flatMap((hover) => hover.contents || [])
    .map((content) => (typeof content === "string" ? content : content.value || ""))
    .join("\n");
}

function locationPath(location) {
  return (location.uri || location.targetUri)?.fsPath;
}

function symbolNames(symbols) {
  return symbols.flatMap((symbol) => [symbol.name, ...symbolNames(symbol.children || [])]);
}

async function fontPreviewStatus(port) {
  // Reopening the preview replaces its webview execution context. Discover it
  // again on each poll so a context destroyed during loading cannot pin the
  // entire retry to the previous document.
  const { browser, context } = await previewContext(port, "sniglet.otf font preview");
  try {
    return await browser.evaluate("document.getElementById('status')?.textContent", context);
  } finally {
    browser.dispose();
  }
}

async function retry(operation, predicate, description, timeoutMs = 10000) {
  const deadline = Date.now() + timeoutMs;
  let result;
  let lastError;

  while (Date.now() < deadline) {
    try {
      result = await operation();
      if (predicate(result)) {
        return result;
      }
    } catch (error) {
      lastError = error;
    }
    await delay(50);
  }

  throw new Error(
    `Timed out waiting for ${description}.${lastError ? ` Last error: ${lastError.message}` : ""}`,
  );
}

function delay(milliseconds) {
  return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

module.exports = {
  run,
};
