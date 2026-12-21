"use strict";

const fs = require("node:fs");
const path = require("node:path");
const esbuild = require("esbuild");

buildGraph("src/shader-graph/webview/graph.js", "dist/shader-graph");
buildGraph("src/shared/preview-graph/flow.jsx", "dist/preview-graph");

function buildGraph(entry, output) {
  const { metafile } = esbuild.buildSync({
    entryPoints: [entry],
    bundle: true,
    platform: "browser",
    minify: true,
    metafile: true,
    outdir: output,
  });

// node_modules is excluded from the VSIX. Ship the license of each library
// included in the offline webview bundle alongside its scripts and styles.
  const packages = new Set();
  for (const file of Object.keys(metafile.inputs)) {
    const parts = file.split("/");
    const root = parts.lastIndexOf("node_modules");
    if (root < 0) continue;
    packages.add(parts.slice(0, root + (parts[root + 1].startsWith("@") ? 3 : 2)).join("/"));
  }
  const notices = [...packages].sort().map(directory => {
    const { name, version } = JSON.parse(fs.readFileSync(path.join(directory, "package.json"), "utf8"));
    const file = fs.readdirSync(directory).find(item => /^license(\.md|\.txt)?$/i.test(item));
    if (!file) throw new Error("Missing license for " + name);
    return name + " " + version + "\n" + fs.readFileSync(path.join(directory, file), "utf8");
  });
  fs.writeFileSync(path.join(output, "THIRD-PARTY-NOTICES.txt"), notices.join("\n\n"));
}
