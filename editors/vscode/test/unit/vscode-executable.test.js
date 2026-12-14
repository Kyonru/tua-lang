"use strict";

const assert = require("assert/strict");
const path = require("node:path");
const test = require("node:test");
const {
  downloadVSCodeExecutable,
  localVSCodeCliArgs,
  MACOS_EXECUTABLES,
  localVSCodeExecutable,
} = require("../vscode-executable");

test("an explicit VS Code executable overrides platform detection", () => {
  assert.equal(
    localVSCodeExecutable({
      env: { VSCODE_EXECUTABLE_PATH: "/custom/code" },
      existsSync: () => false,
      platform: "darwin",
    }),
    "/custom/code",
  );
});

test("macOS detection prefers the current Code executable", () => {
  assert.equal(
    localVSCodeExecutable({
      env: {},
      existsSync: (candidate) => candidate === MACOS_EXECUTABLES[0],
      platform: "darwin",
    }),
    "/Applications/Visual Studio Code.app/Contents/MacOS/Code",
  );
});

test("macOS detection retains the legacy Electron fallback", () => {
  assert.equal(
    localVSCodeExecutable({
      env: {},
      existsSync: (candidate) => candidate === MACOS_EXECUTABLES[1],
      platform: "darwin",
    }),
    "/Applications/Visual Studio Code.app/Contents/MacOS/Electron",
  );
});

test("unsupported platforms let @vscode/test-electron select its executable", () => {
  assert.equal(
    localVSCodeExecutable({ env: {}, existsSync: () => true, platform: "linux" }),
    undefined,
  );
});


test("the pinned macOS download finds Code when the test library returns Electron", async () => {
  const directory = path.join("downloads", "Visual Studio Code.app", "Contents", "MacOS");
  const electron = path.join(directory, "Electron");
  const code = path.join(directory, "Code");
  const version = "1.142.0";
  assert.equal(await downloadVSCodeExecutable({
    version,
    platform: "darwin",
    existsSync: candidate => candidate === code,
    download: async options => {
      assert.deepEqual(options, { version, timeout: 30000 });
      return electron;
    },
  }), code);
});

test("a transient version lookup can recover without switching editor versions", async () => {
  let attempts = 0;
  const version = "1.142.0";
  const executable = await downloadVSCodeExecutable({
    version,
    platform: "linux",
    download: async options => {
      assert.equal(options.version, version);
      if (++attempts === 1) throw Object.assign(new Error("DNS lookup timed out"), { code: "EAI_AGAIN" });
      return "/installed/code";
    },
  });
  assert.equal(executable, "/installed/code");
  assert.equal(attempts, 2);
});

test("installed VSIX testing resolves VSCodium's sibling CLI and preserves arguments", () => {
  const args = ["/app/bin/code", "--user-data-dir=/tmp/profile"];
  assert.deepEqual(localVSCodeCliArgs("/app/VSCodium", {
    resolve: () => args,
    existsSync: candidate => candidate === "/app/bin/codium",
  }), ["/app/bin/codium", args[1]]);
  assert.deepEqual(args, ["/app/bin/code", "--user-data-dir=/tmp/profile"]);
});

test("installed VSIX testing preserves an existing Code CLI", () => {
  const args = ["/app/bin/code", "--profile=test"];
  assert.deepEqual(localVSCodeCliArgs("/app/Code", {
    resolve: () => args, existsSync: () => true,
  }), args);
});

test("installed VSIX testing does not invent an absent CLI", () => {
  const args = ["/app/bin/code"];
  assert.deepEqual(localVSCodeCliArgs("/app/Code", {
    resolve: () => args, existsSync: () => false,
  }), args);
});
