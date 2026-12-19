"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { parse } = require("jsonc-parser");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueSetup(mainPath) {
  const root = vscode.workspace.workspaceFolders[0].uri.fsPath;
  const config = path.join(root, "tua.toml");
  fs.appendFileSync(config, "# preserve existing notes\n");
  const cspell = path.join(root, "cspell.json");
  fs.writeFileSync(cspell, '{\n  // Existing project vocabulary\n  "words": ["harborfolk"]\n}\n');
  await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(mainPath));
  await vscode.commands.executeCommand("tua.setup.dialogue");
  const { browser, context } = await previewContext(process.env.TUA_REAL_SERVER_CDP_PORT, "Dialogue Setup");
  const evaluate = expression => browser.evaluate(expression, context);
  const field = (name, value) => evaluate(`(() => {
    const input = document.querySelector('[data-field="${name}"]');
    input.value = ${JSON.stringify(value)};
    input.dispatchEvent(new Event("input", { bubbles: true }));
  })()`);
  const selectTab = async name => {
    await waitFor(() => evaluate(`!document.getElementById("tab-${name}").disabled`), `${name} tab enabled`);
    await evaluate(`document.getElementById("tab-${name}").click()`);
    assert.equal(await evaluate(`document.getElementById("panel-${name}").hidden`), false);
    assert.equal(await evaluate('document.querySelectorAll(\'[role="tabpanel"]:not([hidden])\').length'), 1);
  };
  const action = async name => {
    await waitFor(() => evaluate(`(() => {
      const button = document.querySelector('[data-action="${name}"]');
      return !button.disabled && button.getClientRects().length > 0;
    })()`), `${name} enabled and visible`);
    return evaluate(`document.querySelector('[data-action="${name}"]').click()`);
  };
  const status = text => waitFor(() => evaluate(`document.getElementById("status").textContent.includes(${JSON.stringify(text)})`), text);
  try {
    await status("Ready");
    assert.equal(await evaluate('document.querySelector(\'[data-field="source"]\').value'), "src");
    assert.equal(await evaluate('document.getElementById("tab-project").getAttribute("aria-selected")'), "true");
    await field("dialogue.directory", "../escape");
    await action("preview");
    await status("relative directory");
    await field("dialogue.directory", "story");
    assert.equal(await evaluate('document.getElementById("draftState").textContent'), "Unsaved project settings");
    await selectTab("preview");
    assert.equal(await evaluate('document.querySelector(\'[data-field="dialogue.preview_view"]\').value'), "flow");
    await field("dialogue.preview_view", "read");
    await selectTab("localization");
    await evaluate('document.querySelector(\'[data-field="i18n.enabled"]\').checked = true');
    for (const [index, locale] of ["en", "es"].entries()) {
      await action("addCatalog");
      await evaluate(`document.querySelectorAll("[data-locale]")[${index}].value = "${locale}"; document.querySelectorAll("[data-path]")[${index}].value = "locales/${locale}.lua"`);
    }
    fs.mkdirSync(path.join(root, "src/locales"), { recursive: true });
    fs.writeFileSync(path.join(root, "src/locales/en.lua"), 'return { en = { greeting = "Welcome" } }\n');
    fs.writeFileSync(path.join(root, "src/locales/es.lua"), 'return { es = { zzqkey = "Bienvenido, zzqtranslation" } }\n');
    await action("preview");
    await status("Review the proposed configuration");
    assert(!fs.readFileSync(config, "utf8").includes("story"));
    assert.match(await evaluate('document.getElementById("proposalText").textContent'), /directory = "story"/);
    await action("apply");
    await status("Project settings saved");
    const saved = fs.readFileSync(config, "utf8");
    assert.match(saved, /# preserve existing notes/);
    assert.match(saved, /main = "main.tua"/);
    assert.match(saved, /preview_view = "read"/);
    assert.equal(await evaluate('document.getElementById("draftState").textContent'), "No unapplied settings");
    await selectTab("project");
    assert.equal(await evaluate('document.querySelector(\'[data-field="dialogue.directory"]\').value'), "story");
    await evaluate(`document.getElementById("tab-project").dispatchEvent(new KeyboardEvent("keydown", { key: "End", bubbles: true }))`);
    assert.equal(await evaluate('document.getElementById("tab-spelling").getAttribute("aria-selected")'), "true");
    assert.equal(await evaluate('document.activeElement.id'), "tab-spelling");
    await evaluate('document.getElementById("locales").value = "en,es"');
    await action("configureSpell");
    await status("Project spelling configured");
    const fragment = path.join(root, ".vscode/tua-dialogue.cspell.json");
    const vocabulary = path.join(root, ".vscode/tua-dialogue-words.txt");
    const configured = JSON.parse(fs.readFileSync(fragment));
    assert.equal(configured.languageSettings[0].language, "en,es");
    assert.equal(configured.overrides.find(override => override.filename === "src/locales/es.lua").language, "es");
    assert.match(fs.readFileSync(cspell, "utf8"), /Existing project vocabulary/);
    assert.deepEqual(parse(fs.readFileSync(cspell, "utf8")).words, ["harborfolk"]);
    fs.writeFileSync(vocabulary, "Beaconfolk\n");
    await evaluate('document.getElementById("locales").value = "en"');
    await action("configureSpell");
    await waitFor(() => JSON.parse(fs.readFileSync(fragment)).languageSettings[0].language === "en", "remove Spanish from active locales");
    assert.equal(fs.readFileSync(vocabulary, "utf8"), "Beaconfolk\n");
    assert.equal(parse(fs.readFileSync(cspell, "utf8")).import.length, 1);
    assert.match(await evaluate('document.getElementById("spellState").textContent'), /optional|installed/i);
    assert.equal(browser.errors.length, 0, JSON.stringify(browser.errors));
    const screenshot = process.env.TUA_DIALOGUE_SETUP_SCREENSHOT;
    if (screenshot) {
      const targets = await (await fetch(`http://127.0.0.1:${process.env.TUA_REAL_SERVER_CDP_PORT}/json/list`)).json();
      const page = await BrowserSession.connect(targets.find(target => target.type === "page").webSocketDebuggerUrl);
      try {
        const capture = async suffix => {
          const image = await page.send("Page.captureScreenshot", { format: "png" });
          const parsed = path.parse(screenshot);
          fs.writeFileSync(path.join(parsed.dir, parsed.name + suffix + parsed.ext), Buffer.from(image.data, "base64"));
        };
        await vscode.commands.executeCommand("notifications.clearAll");
        await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
        await selectTab("project");
        await capture("");
        await selectTab("localization");
        await capture("-localization");
        await selectTab("spelling");
        await capture("-spelling");
        await page.send("Emulation.setDeviceMetricsOverride", { width: 760, height: 850, deviceScaleFactor: 1, mobile: false });
        await waitFor(() => evaluate("innerWidth <= 720"), "narrow setup layout");
        assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true);
        assert.equal(await evaluate("document.querySelector('main').scrollWidth <= document.querySelector('main').clientWidth"), true);
        assert.equal(await evaluate("document.querySelector('[role=tablist]').getAttribute('aria-orientation')"), "horizontal");
        await selectTab("localization");
        await capture("-narrow");
        await page.send("Emulation.clearDeviceMetricsOverride");
        const theme = vscode.workspace.getConfiguration("workbench");
        const previous = theme.inspect("colorTheme").globalValue;
        try {
          await theme.update("colorTheme", "Light Modern", vscode.ConfigurationTarget.Global);
          await waitFor(() => evaluate('document.body.classList.contains("vscode-light")'), "light setup theme");
          await selectTab("project");
          await capture("-light");
        } finally {
          await theme.update("colorTheme", previous, vscode.ConfigurationTarget.Global);
        }
      } finally {
        page.dispose();
      }
    }
  } finally {
    browser.dispose();
  }
  const spelling = vscode.extensions.getExtension("streetsidesoftware.code-spell-checker");
  if (spelling) {
    const dialogue = path.join(root, "src/spelling.tdialogue");
    fs.writeFileSync(dialogue, "@dialogue 1\n[zzqsyntax]\n// @id zzqidentity\n: Hello zzqprose Beaconfolk. (end)\n");
    const document = await vscode.workspace.openTextDocument(dialogue);
    await vscode.window.showTextDocument(document);
    let lastIssues = [];
    const diagnostics = await waitFor(() => {
      const issues = vscode.languages.getDiagnostics(document.uri).filter(issue => /spell/i.test(issue.source || ""));
      lastIssues = issues;
      return issues.some(issue => issue.message.includes("zzqprose")) && !issues.some(issue => /zzqsyntax|zzqidentity|Beaconfolk/.test(issue.message)) ? issues : false;
    }, "installed CSpell detects dialogue prose", 30000).catch(error => { throw new Error(error.message + ": " + JSON.stringify(lastIssues)); });
    assert(!diagnostics.some(issue => /zzqsyntax|zzqidentity|Beaconfolk/.test(issue.message)), JSON.stringify(diagnostics));
    const catalog = await vscode.workspace.openTextDocument(path.join(root, "src/locales/es.lua"));
    await vscode.window.showTextDocument(catalog);
    let translationIssues = [];
    await waitFor(() => {
      translationIssues = vscode.languages.getDiagnostics(catalog.uri).filter(issue => /spell/i.test(issue.source || ""));
      return translationIssues.some(issue => issue.message.includes("zzqtranslation"))
        && !translationIssues.some(issue => /zzqkey|Bienvenido/.test(issue.message));
    }, "Spanish catalog spelling covers translation values", 30000).catch(error => {
      throw new Error(error.message + ": " + JSON.stringify(translationIssues));
    });
  }
  const setupTab = vscode.window.tabGroups.all.flatMap(group => group.tabs).find(tab => tab.input instanceof vscode.TabInputWebview && tab.input.viewType.endsWith("tuaDialogueSetup"));
  assert(setupTab);
  await vscode.window.tabGroups.close(setupTab);
  // A fresh project is allowed to open the form without creating a config.
  const document = await vscode.workspace.openTextDocument(config);
  await vscode.window.tabGroups.close(vscode.window.tabGroups.all.flatMap(group => group.tabs).filter(tab => tab.input instanceof vscode.TabInputText && tab.input.uri.toString() === document.uri.toString()));
  fs.unlinkSync(config);
  await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(mainPath));
  await vscode.commands.executeCommand("tua.setup.dialogue");
  const fresh = await previewContext(process.env.TUA_REAL_SERVER_CDP_PORT, "Dialogue Setup");
  try {
    await waitFor(() => fresh.browser.evaluate('document.getElementById("configInfo").textContent.includes("No tua.toml found")', fresh.context), "fresh project settings");
    assert(!fs.existsSync(config));
    await waitFor(() => fresh.browser.evaluate('!document.querySelector(\'[data-action="apply"]\').disabled', fresh.context), "fresh apply enabled");
    await fresh.browser.evaluate('document.querySelector(\'[data-action="apply"]\').click()', fresh.context);
    await waitFor(() => fs.existsSync(config), "fresh project configuration created").catch(async error => {
      throw new Error(error.message + ": " + await fresh.browser.evaluate('document.getElementById("status").textContent', fresh.context));
    });
    assert.match(fs.readFileSync(config, "utf8"), /language = "luau"/);
    await waitFor(() => fresh.browser.evaluate('!document.getElementById("tab-spelling").disabled', fresh.context), "fresh spelling enabled");
    await fresh.browser.evaluate('document.getElementById("tab-spelling").click()', fresh.context);
    fs.unlinkSync(cspell);
    fs.writeFileSync(path.join(root, "cspell.yaml"), "version: '0.2'\nwords: [harborfolk]\n");
    await fresh.browser.evaluate('document.querySelector(\'[data-action="configureSpell"]\').click()', fresh.context);
    await waitFor(() => fresh.browser.evaluate('document.getElementById("status").textContent.includes("through cSpell.import")', fresh.context), "workspace CSpell import");
    const imports = spelling
      ? vscode.workspace.getConfiguration("cSpell", vscode.Uri.file(root)).inspect("import").workspaceValue
      : parse(fs.readFileSync(path.join(root, ".vscode/settings.json"), "utf8"))["cSpell.import"];
    assert(imports.includes("${workspaceFolder}/.vscode/tua-dialogue.cspell.json"), JSON.stringify(imports));
    assert.equal(fs.readFileSync(path.join(root, "cspell.yaml"), "utf8"), "version: '0.2'\nwords: [harborfolk]\n");
    if (spelling) {
      const freshScript = path.join(root, "src", "portable-spelling.tdialogue");
      fs.writeFileSync(freshScript, "@dialogue 1\n[zzqsection]\n// @id zzqidentity\n: Hello zzqprose harborfolk. (end)\n");
      const document = await vscode.workspace.openTextDocument(freshScript);
      await vscode.window.showTextDocument(document);
      await waitFor(() => {
        const problems = vscode.languages.getDiagnostics(document.uri).filter(issue => /spell/i.test(issue.source || ""));
        return problems.some(issue => issue.message.includes("zzqprose")) &&
          !problems.some(issue => /zzqsection|zzqidentity|harborfolk/.test(issue.message));
      }, "portable CSpell import checks prose and retains YAML vocabulary", 30000);
    }
  } finally {
    fresh.browser.dispose();
  }
  console.log("REAL_SERVER_DIALOGUE_SETUP config proposals, preservation, spelling locales and fresh project creation");
}

module.exports = { verifyDialogueSetup };
