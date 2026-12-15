"use strict";

const assert = require("node:assert/strict");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");

// Executed in the webview. Resolve CSS colors through Chromium, including
// color-mix() and alpha on the SVG path and its parent edge group.
function measureGraph() {
  const style = selector => getComputedStyle(document.querySelector(selector));
  const pixel = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  function paint(color, opacity = 1, background) {
    pixel.clearRect(0, 0, 1, 1);
    pixel.globalAlpha = 1;
    if (background) {
      pixel.fillStyle = background;
      pixel.fillRect(0, 0, 1, 1);
    }
    pixel.globalAlpha = opacity;
    pixel.fillStyle = color;
    pixel.fillRect(0, 0, 1, 1);
    return [...pixel.getImageData(0, 0, 1, 1).data];
  }
  const background = style(".react-flow__background").backgroundColor;
  const wires = {};
  for (const kind of ["structure", "expression", "uniform"]) {
    const edge = ".react-flow__edge." + kind;
    const line = style(edge + " .react-flow__edge-path");
    wires[kind] = paint(line.stroke, style(edge).opacity * line.opacity * line.strokeOpacity, background);
  }
  return {
    scheme: style("body").colorScheme,
    editor: paint(style("body").getPropertyValue("--vscode-editor-background")),
    canvas: paint(style(".react-flow").backgroundColor),
    background: paint(background),
    viewport: style(".react-flow__viewport").transform,
    selected: document.querySelector('.node[aria-pressed="true"]').dataset.node,
    wires,
  };
}

function luminance([r, g, b]) {
  const linear = [r, g, b].map(value => value / 255)
    .map(value => value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
  return linear[0] * 0.2126 + linear[1] * 0.7152 + linear[2] * 0.0722;
}

module.exports = async function checkGraphThemes(view, capture) {
  const settings = vscode.workspace.getConfiguration("workbench");
  const previous = settings.inspect("colorTheme").globalValue;
  const themes = [
    ["Default Dark Modern", "vscode-dark"],
    ["Default Light Modern", "vscode-light"],
    ["Default High Contrast", "vscode-high-contrast"],
    ["Default High Contrast Light", "vscode-high-contrast-light"],
  ];
  const selected = await view.evaluate(`document.querySelector('.node[aria-pressed="true"]').dataset.node`);
  let minimum = Infinity;
  try {
    for (const zoom of ["fit", "zoom-reset"]) {
      await view.evaluate(`new Promise(resolve => {
        document.getElementById("${zoom}").click();
        requestAnimationFrame(() => requestAnimationFrame(() => resolve(true)));
      })`);
      if (zoom === "zoom-reset") {
        assert.equal(await view.evaluate('document.getElementById("zoom-reset").textContent'), "100%");
      }
      let viewport;
      for (const [name, kind] of themes) {
        await settings.update("colorTheme", name, vscode.ConfigurationTarget.Global);
        await waitFor(() => view.evaluate(`document.body.dataset.vscodeThemeKind === "${kind}"`), name);
        const sample = await view.evaluate(`(${measureGraph})()`);
        const label = name + " at " + zoom;
        assert.equal(sample.scheme, kind.endsWith("-light") ? "light" : "dark", label + " native controls");
        assert.deepEqual(sample.canvas, sample.editor, label + " canvas");
        assert.deepEqual(sample.background, sample.editor, label + " grid background");
        assert.equal(sample.selected, selected, label + " keeps the selected node");
        viewport ??= sample.viewport;
        assert.equal(sample.viewport, viewport, label + " keeps the same view");
        const base = luminance(sample.editor);
        for (const [wire, rgb] of Object.entries(sample.wires)) {
          const ink = luminance(rgb);
          const ratio = (Math.max(ink, base) + 0.05) / (Math.min(ink, base) + 0.05);
          assert(ratio >= 3, label + " " + wire + " contrast " + ratio.toFixed(2));
          minimum = Math.min(minimum, ratio);
        }
        await capture(kind + "-" + zoom);
      }
    }
  } finally {
    await settings.update("colorTheme", previous, vscode.ConfigurationTarget.Global);
  }
  console.log("SHADER_GRAPH_THEMES passed dark, light and both high contrast themes at Fit and 100%, minimum wire contrast", minimum.toFixed(2));
};
