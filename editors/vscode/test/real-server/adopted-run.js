"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const { runTests, downloadAndUnzipVSCode } = require("@vscode/test-electron");
const { localVSCodeExecutable, localVSCodeCliArgs } = require("../vscode-executable");

async function main() {
  const vsix = process.env.TUA_TEST_VSIX;
  assert(vsix && fs.existsSync(vsix), "Set TUA_TEST_VSIX to the locally qualified native package");
  let executable = localVSCodeExecutable();
  if (!executable && process.env.TUA_TEST_DOWNLOAD_VSCODE === "1") {
    executable = await downloadAndUnzipVSCode();
  }
  assert(executable, "Set VSCODE_EXECUTABLE_PATH to a local editor or explicitly prepare a test editor");
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), "tua-adopted-vsix-"));
  try {
    const project = path.join(temp, "project");
    const source = path.join(project, "src");
    fs.mkdirSync(source, { recursive: true });
    fs.writeFileSync(path.join(project, "tua.toml"),
      'language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n');
    fs.writeFileSync(path.join(source, "factory.luau"),
      'local function create()\n  return { score = 4 }\nend\nreturn { create = create }\n');
    fs.writeFileSync(path.join(source, "main.tua"), `local Factory = require("./factory")
local value = Factory.create()
local score: number = value.score
local Position = ECS.component("Position", { x = "number", y = "number" })
local world = ECS.world()
local system = ECS.system(world, { Position }, function(_, position, dt)
  position.x += dt
end)
world:add(world:create(), Position, { x = 2, y = 3 })
system:update(0.1)
`);
    const user = path.join(temp, "user");
    const extensions = path.join(temp, "extensions");
    const [cli, ...cliArgs] = localVSCodeCliArgs(executable);
    const installation = spawnSync(cli, [...cliArgs, "--user-data-dir", user, "--extensions-dir", extensions,
      "--install-extension", path.resolve(vsix), "--force"], { stdio: "inherit", timeout: 120000, shell: process.platform === "win32" });
    assert.equal(installation.status, 0, installation.error?.message);
    const entry = fs.readdirSync(extensions).find(name => name.toLowerCase().startsWith("solenodontelabs.tua-"));
    assert(entry, "native extension was not installed");
    delete process.env.TUA_SERVER_PATH;
    await runTests({
      vscodeExecutablePath: executable,
      extensionDevelopmentPath: path.join(extensions, entry),
      extensionTestsPath: path.join(__dirname, "adopted-surface-suite.js"),
      extensionTestsEnv: { TUA_EXPECTED_EXTENSION_PATH: path.join(extensions, entry) },
      launchArgs: [project, "--disable-workspace-trust", "--disable-extensions",
        "--user-data-dir=" + user, "--extensions-dir=" + extensions,
        "--disable-updates", "--disable-telemetry"],
      reuseMachineInstall: true,
    });
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
