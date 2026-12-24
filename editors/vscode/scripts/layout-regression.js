"use strict";
// Explicit native replay. Use a fresh destination so the evidence stays intact.
const fs = require("node:fs/promises");
const path = require("node:path");
const { captureLayouts, captureHtml, compareLayouts, validateCases } = require("../src/inspector/layout-captures");

async function main() {
  const [project, build, target, baseline] = process.argv.slice(2);
  if (!target) throw Error("Usage: node layout-regression.js PROJECT BUILD NEW_OUTPUT [BASELINE]");
  const cwd = path.resolve(project);
  const result = await captureLayouts({
    cwd, outputDirectory: path.resolve(cwd, build),
    assetsDirectory: path.resolve(__dirname, "../assets/inspector"),
    loveCommand: process.env.TUA_LOVE || "love", tuaCommand: process.env.TUA_BIN || "tua",
  });
  let changes;
  if (baseline) {
    const file = path.join(baseline, "bounds.json");
    if ((await fs.stat(file)).size > 16 * 1024 * 1024) throw Error("Baseline exceeds 16 MiB");
    const prior = validateCases(JSON.parse(await fs.readFile(file, "utf8")));
    changes = compareLayouts(prior, result);
  }
  await fs.mkdir(target);
  const write = (name, data) => fs.writeFile(path.join(target, name), data, { flag: "wx" });
  for (const view of result) await write(view.id + ".png", view.frame);
  await write("bounds.json", JSON.stringify(result.map(({ frame, ...row }) => row), null, 2));
  await write("index.html", captureHtml(result, changes));
  if (changes) await write("changes.json", JSON.stringify(changes, null, 2));
  console.log(result.length, "views captured in", target);
  if (changes?.length) {
    console.error("Changed views:", changes.map(item => item.id).join(", "));
    process.exitCode = 1;
  }
}
main().catch(error => { console.error(error.message); process.exitCode = 2; });
