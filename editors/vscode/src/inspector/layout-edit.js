"use strict";
const { literalWidth, matchesLaunch } = require("./origins");

// Only session-owned rows can enter this flow. Never accept a file or a
// range from a command argument or from the player.
function layoutEdits(vscode) {
  const previews = new Map();
  let serial = 0;
  const provider = vscode.workspace.registerTextDocumentContentProvider("tua-layout-diff", {
    provideTextDocumentContent: uri => previews.get(uri.toString()) || "",
  });
  const stale = () => vscode.window.showWarningMessage("The source, selection or player changed. Run again to review this width.");
  const checked = async (document, edit, origin) => {
    const definitions = await vscode.commands.executeCommand("vscode.executeDefinitionProvider",
      document.uri, new vscode.Position(edit.line, edit.member));
    return definitions?.length === 1 &&
      (definitions[0].uri || definitions[0].targetUri)?.toString() === "tua:/builtins/Layout." + origin.constructorName + ".luau";
  };
  async function apply(current) {
    const start = current();
    if (!start?.origin || !vscode.workspace.isTrusted || start.origin.generated) return stale();
    const { origin, data } = start;
    const document = await vscode.workspace.openTextDocument(vscode.Uri.file(origin.path));
    const version = document.version;
    const text = document.getText();
    const edit = literalWidth(origin, text, data);
    if (!edit || !await checked(document, edit, origin)) return stale();
    const range = new vscode.Range(edit.line, edit.start, edit.line, edit.start + edit.length);
    const next = text.slice(0, document.offsetAt(range.start)) + edit.value + text.slice(document.offsetAt(range.end));
    const uri = vscode.Uri.parse("tua-layout-diff:/" + ++serial + "/preview.tua");
    previews.set(uri.toString(), next);
    try {
      await vscode.commands.executeCommand("vscode.diff", document.uri, uri, origin.name + " · Review width", { preview: true });
      const answer = await vscode.window.showInformationMessage(
        "Replace " + origin.name + " width " + data.original + " with " + edit.value + " px?", "Apply to source", "Cancel");
      if (answer !== "Apply to source") return;
      if (!await checked(document, edit, origin)) return stale();
      const live = current();
      if (!vscode.workspace.isTrusted || document.isClosed || document.version !== version ||
          !live || live.origin !== origin || live.data?.temporary !== data.temporary ||
          !literalWidth(origin, document.getText(), live.data)) return stale();
      const change = new vscode.WorkspaceEdit();
      change.replace(document.uri, range, edit.value);
      if (!await vscode.workspace.applyEdit(change)) return stale();
      await vscode.window.showTextDocument(document, { selection: range, preview: false });
    } finally {
      previews.delete(uri.toString());
    }
  }
  const candidates = new WeakMap();
  function available(origin, data) {
    if (!origin || !Number.isFinite(data?.temporary)) return false;
    const document = vscode.workspace.textDocuments.find(doc => doc.uri.fsPath === origin.path);
    // A sample can arrive every 100 ms. Reuse the current document version,
    // or a disk candidate until the next status tick. Apply always rechecks.
    const revision = document ? document.version : Math.floor(Date.now() / 1000);
    const previous = candidates.get(origin);
    if (previous && previous.revision === revision && previous.document === document &&
        previous.width === data.temporary && previous.unique === data.unique) return previous.allowed;
    const text = matchesLaunch(origin, document);
    const allowed = !!text && !!literalWidth(origin, text, data);
    candidates.set(origin, { revision, document, width: data.temporary, unique: data.unique, allowed });
    return allowed;
  }
  return { apply, available, dispose: () => provider.dispose() };
}

module.exports = { layoutEdits };
