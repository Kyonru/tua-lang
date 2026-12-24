"use strict";
const { literalEdits, proposals, matchesLaunch } = require("./origins");

// Only session-owned rows can enter this flow. Never accept a file or a
// range from a command argument or from the player.
function layoutEdits(vscode) {
  const previews = new Map();
  let serial = 0;
  const provider = vscode.workspace.registerTextDocumentContentProvider("tua-layout-diff", {
    provideTextDocumentContent: uri => previews.get(uri.toString()) || "",
  });
  const stale = () => vscode.window.showWarningMessage("The source, selection or player changed. Run again to review these changes.");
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
    const edits = literalEdits(origin, text, data);
    if (!edits || !await checked(document, edits[0], origin)) return stale();
    const ranges = edits.map(edit => new vscode.Range(edit.line, edit.start, edit.line, edit.start + edit.length));
    let next = text;
    for (const [i, range] of ranges.entries()) {
      next = next.slice(0, document.offsetAt(range.start)) + edits[i].value + next.slice(document.offsetAt(range.end));
    }
    const label = edits.map(e => e.name).join(", ");
    const uri = vscode.Uri.parse("tua-layout-diff:/" + ++serial + "/preview.tua");
    previews.set(uri.toString(), next);
    try {
      await vscode.commands.executeCommand("vscode.diff", document.uri, uri, origin.name + " · Review " + label, { preview: true });
      const answer = await vscode.window.showInformationMessage(
        "Apply " + edits.map(e => e.name + " " + e.previous + " → " + e.value + " px").join(", ") + " to " + origin.name + "?", "Apply to source", "Cancel");
      if (answer !== "Apply to source") return;
      if (!await checked(document, edits[0], origin)) return stale();
      const live = current();
      if (!vscode.workspace.isTrusted || document.isClosed || document.version !== version ||
          !live || live.origin !== origin || JSON.stringify(literalEdits(origin, document.getText(), live.data)) !== JSON.stringify(edits)) return stale();
      const change = new vscode.WorkspaceEdit();
      for (const [i, range] of ranges.entries()) change.replace(document.uri, range, edits[i].value);
      if (!await vscode.workspace.applyEdit(change)) return stale();
      await vscode.window.showTextDocument(document, { selection: ranges[0], preview: false });
    } finally {
      previews.delete(uri.toString());
    }
  }
  const candidates = new WeakMap();
  function available(origin, data) {
    if (!origin || (!data?.changes && !Number.isFinite(data?.temporary))) return false;
    const signature = JSON.stringify(proposals(data));
    const document = vscode.workspace.textDocuments.find(doc => doc.uri.fsPath === origin.path);
    // A sample can arrive every 100 ms. Reuse the current document version,
    // or a disk candidate until the next status tick. Apply always rechecks.
    const revision = document ? document.version : Math.floor(Date.now() / 1000);
    const previous = candidates.get(origin);
    if (previous && previous.revision === revision && previous.document === document &&
        previous.signature === signature && previous.unique === data.unique) return previous.allowed;
    const text = matchesLaunch(origin, document);
    const allowed = !!text && !!literalEdits(origin, text, data);
    candidates.set(origin, { revision, document, signature, unique: data.unique, allowed });
    return allowed;
  }
  return { apply, available, dispose: () => provider.dispose() };
}

module.exports = { layoutEdits };
