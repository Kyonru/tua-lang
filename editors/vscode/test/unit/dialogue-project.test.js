"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");
const { pathToFileURL, fileURLToPath } = require("node:url");
const { buildSync } = require("esbuild");

test("dialogue contract creation uses project templates and preserves an existing module", async () => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), "tua-dialogue-contract-"));
  const source = path.join(root, "src");
  let destination = path.join(source, "actions.tua");
  const file = fsPath => ({ scheme: "file", fsPath, toString: () => pathToFileURL(fsPath).href });
  const commands = new Map();
  const errors = [];
  const opened = [];
  const dispose = () => ({ dispose() {} });
  const vscode = {
    Uri: { file, parse: value => file(fileURLToPath(value)) },
    commands: {
      registerCommand(name, handler) {
        commands.set(name, handler);
        return dispose();
      },
    },
    window: {
      showQuickPick: async items => items.find(item => item.label === "Dialogue actions"),
      showSaveDialog: async () => file(destination),
      showTextDocument: async uri => opened.push(uri.fsPath),
      showErrorMessage: async message => errors.push(message),
    },
    workspace: {
      getWorkspaceFolder: () => ({ uri: file(root) }),
      createFileSystemWatcher: () => ({ ...dispose(), onDidCreate: dispose, onDidChange: dispose, onDidDelete: dispose }),
      onDidChangeTextDocument: dispose,
      onDidCloseTextDocument: dispose,
    },
  };
  const bundled = buildSync({
    entryPoints: [path.resolve(__dirname, "../../src/dialogue/project.js")],
    bundle: true, platform: "node", format: "cjs", packages: "external", external: ["vscode"], write: false,
  }).outputFiles[0].text;
  const context = { module: { exports: {} }, require: name => name === "vscode" ? vscode : require(name), setTimeout, clearTimeout, process };
  vm.runInNewContext(bundled, context);
  const provider = context.module.exports.registerDialogueProject({
    getClient: () => ({ sendRequest: async () => ({ root: file(root).toString(), sourceRoot: file(source).toString(), documents: [] }) }),
  });
  try {
    const create = commands.get("tua.dialogue.createContract");
    await create(file(root));
    assert.deepEqual(errors, []);
    const authored = await fs.readFile(destination, "utf8");
    assert.match(authored, /return Dialogue\.actions/);
    assert.match(authored, /payload = Save\.shape/);
    assert.deepEqual(opened, [destination]);
    await create(file(root));
    assert.equal(await fs.readFile(destination, "utf8"), authored);
    assert.equal(errors.length, 1);
    destination = path.join(source, "cast.tua");
    const created = await create(file(root), "Dialogue characters");
    assert.equal(created.fsPath, destination);
    assert.match(await fs.readFile(destination, "utf8"), /Guide = \{/);
    assert.deepEqual(opened, [path.join(source, "actions.tua"), destination]);
    assert.equal(errors.length, 1);
  } finally {
    provider.dispose();
    await fs.rm(root, { recursive: true, force: true });
  }
});
