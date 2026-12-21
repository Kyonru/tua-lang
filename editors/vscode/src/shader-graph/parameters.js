"use strict";

const path = require("node:path");
const { randomBytes } = require("node:crypto");
const vscode = require("vscode");
const { projectLayoutForUri, isPathInside } = require("../editor/project-layout");

async function textureChoices(controller, client, selected) {
  const layout = await projectLayoutForUri(controller.document.uri, controller.getClient);
  if (!layout) return [];
  const response = await client.sendRequest("tua/assetInventory", null);
  const choices = [];
  for (const asset of response.inventory.assets) {
    if (asset.category !== "image") continue;
    const uri = vscode.Uri.parse(asset.uri);
    if (uri.scheme !== "file" || !isPathInside(layout.sourceDirectory, uri.fsPath)) continue;
    const relative = path.relative(layout.sourceDirectory, uri.fsPath).split(path.sep).join("/");
    if (!relative || /[\x00-\x1f]/u.test(relative)) continue;
    if (selected !== undefined) {
      if (relative !== selected) continue;
      const stat = await vscode.workspace.fs.stat(uri).catch(() => undefined);
      if (stat?.type !== vscode.FileType.File) continue;
    }
    choices.push(relative);
  }
  return choices.sort();
}

// The file for a project image path that textureChoices lists, or nothing.
// The path is checked again so a webview cannot read outside the project.
async function textureUri(controller, client, relative) {
  if (typeof relative !== "string" || relative.length > 512) return undefined;
  const [listed] = await textureChoices(controller, client, relative);
  if (listed !== relative) return undefined;
  const layout = await projectLayoutForUri(controller.document.uri, controller.getClient);
  const uri = vscode.Uri.file(path.join(layout.sourceDirectory, ...relative.split("/")));
  return isPathInside(layout.sourceDirectory, uri.fsPath) ? uri : undefined;
}

async function parameterMessage(controller, panel, state, node, message) {
  const { documentVersion, type, parameter, token } = message;
  const client = controller.getClient();
  if (!client) throw Error("Tua language server is unavailable.");
  if (type === "confirmParameter") {
    const review = state.parameter;
    state.parameter = undefined;
    if (!review?.patch || review.token !== token || review.client !== client) throw Error("Preview this binding again.");
    await controller.apply(panel, review.patch);
    if (review.binding && controller.document.version === documentVersion + 1) {
      controller.post(panel, { type: "paletteApplied", documentVersion: documentVersion + 1, binding: review.binding });
    }
    return;
  }
  // A literal commit belongs to the document, independent of the active
  // selection, binding review and texture picker. apply checks version and bytes.
  if (type === "parameter" && parameter?.kind === "set") {
    const patch = await client.sendRequest("tua/shaderGraphEdit", {
      ...controller.params(documentVersion), node: node?.id, action: "parameter", parameter,
    });
    if (controller.getClient() !== client || patch.documentVersion !== documentVersion) {
      throw Error("The shader changed. Check the control value again.");
    }
    return controller.apply(panel, patch);
  }
  const request = state.parameter = {};
  const current = () => state.parameter === request && controller.document.version === documentVersion
    && controller.getClient() === client;
  if (type === "textures") {
    const choices = await textureChoices(controller, client, message.path);
    if (current()) controller.post(panel, { type, documentVersion, choices, path: message.path, request: message.request });
    return;
  }
  const params = controller.params(documentVersion);
  const passing = parameter.kind === "passVarying";
  const managing = parameter.kind === "manageVarying";
  const addingVertex = parameter.kind === "addVertexStage";
  const stageOp = passing || managing || addingVertex;
  const action = passing ? { action: "passVarying", from: parameter.from, name: parameter.name }
    : managing ? { action: "manageVarying", varying: parameter.varying }
      : addingVertex ? { action: "addVertexStage" }
        : { action: "parameter", parameter };
  const patch = await client.sendRequest("tua/shaderGraphEdit", { ...params, node: node?.id, ...action });
  if (!current() || patch.documentVersion !== documentVersion) return;
  const consumers = !stageOp && node?.uniform?.name;
  const sites = consumers && ["rename", "demote"].includes(parameter.kind)
    ? (await client.sendRequest("tua/shaderGraph", { ...params, consumers })).sites : [];
  if (!current()) return;
  Object.assign(request, { token: randomBytes(12).toString("hex"), patch, client,
    binding: stageOp || parameter.kind === "demote" ? undefined : parameter.name });
  controller.post(panel, { type: "parameterPreview", documentVersion, token: request.token,
    ...(stageOp ? { stageChanges: patch.stageChanges, oldText: patch.oldText, newText: patch.newText }
      : { oldText: patch.oldText, newText: patch.newText, sites }),
    request: message.request });
}

module.exports = { parameterMessage, textureChoices, textureUri };
