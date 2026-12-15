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
  const values = {};
  for (const type of ["float", "vec2", "vec3", "vec4"]) {
    values[type] = paint(style("#palette-items .palette-glyph[data-glsl=" + type + "]").color);
  }
  const contrast = paint(style("body").getPropertyValue("--vscode-contrastBorder").trim() || "transparent");
  const borders = {};
  for (const selector of ["#show-presets", "#zoom-in", "#close-palette", "#palette-items [data-item]",
    "#palette-items .add-center", "#mode-select"]) {
    borders[selector] = paint(style(selector).borderTopColor);
  }
  return {
    values,
    contrast,
    borders,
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
  function checkBorders(sample, label) {
    for (const [button, color] of Object.entries(sample.borders)) {
      assert.deepEqual(color, sample.contrast, label + " unexpected border on " + button);
    }
  }
  let minimum = Infinity;
  const paletteWasHidden = await view.evaluate('document.getElementById("palette").hidden');
  try {
    // Exercise the host's actual default as well as the named reference themes.
    if (paletteWasHidden) await view.evaluate('document.getElementById("show-palette").click()');
    checkBorders(await view.evaluate(`(${measureGraph})()`), "Default theme");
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
        checkBorders(sample, label);
        assert.equal(sample.scheme, kind.endsWith("-light") ? "light" : "dark", label + " native controls");
        assert.deepEqual(sample.canvas, sample.editor, label + " canvas");
        assert.deepEqual(sample.background, sample.editor, label + " grid background");
        assert.equal(sample.selected, selected, label + " keeps the selected node");
        viewport ??= sample.viewport;
        assert.equal(sample.viewport, viewport, label + " keeps the same view");
        const base = luminance(sample.editor);
        assert.equal(new Set(Object.values(sample.values).map(rgb => rgb.join())).size, 4, label + " distinct value colors");
        for (const [type, rgb] of Object.entries(sample.values)) {
          const ink = luminance(rgb);
          const ratio = (Math.max(ink, base) + 0.05) / (Math.min(ink, base) + 0.05);
          assert(ratio >= 4.5, label + " " + type + " label contrast " + ratio.toFixed(2));
        }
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
    if (paletteWasHidden) await view.evaluate('document.getElementById("close-palette").click()');
    await settings.update("colorTheme", previous, vscode.ConfigurationTarget.Global);
  }
  console.log("SHADER_GRAPH_THEMES passed action borders, dark, light and both high contrast themes at Fit and 100%, minimum wire contrast", minimum.toFixed(2));
};

module.exports.values = async function checkValuePaths(view, wave, original, { replace, contains }) {
  const shader = `extern number time;
vec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen)
{
    vec3 tint = vec3(sin(time), 0.65, 0.9);
    return Texel(texture, uv) * vec4(tint, 1.0);
}
`;
  await replace(wave, original.toString(), shader);
  await waitFor(() => contains(view, "sin(time)"), "render mixed shader values");
  await waitFor(() => view.evaluate('document.querySelectorAll(".react-flow__edge").length === 8'), "mixed shader wires");
  const sample = await view.evaluate(`(() => {
    const cards = [...document.querySelectorAll(".node")];
    const handles = [...document.querySelectorAll(".react-flow__handle")];
    const edges = [...document.querySelectorAll(".react-flow__edge")];
    const card = title => cards.find(el => el.querySelector("strong").textContent === title);
    return {
      cards: cards.map(el => [el.querySelector("strong").textContent, el.dataset.glsl, getComputedStyle(el).borderLeftColor]),
      sockets: handles.map(el => [el.dataset.glsl, getComputedStyle(el).backgroundColor]),
      uv: [...card("uv").querySelectorAll(".source")].map(el => [el.dataset.handleid, el.dataset.glsl]),
      wires: edges.map(el => [el.dataset.glsl, getComputedStyle(el.querySelector(".react-flow__edge-path")).stroke]),
      clear: card("time").getBoundingClientRect().right < card("Sine").getBoundingClientRect().left,
    };
  })()`);
  const colors = new Map();
  for (const [title, type, color] of sample.cards) {
    if (colors.has(type)) assert.equal(color, colors.get(type), title);
    colors.set(type, color);
  }
  assert.equal(new Set(colors.values()).size, 5);
  assert.deepEqual(sample.uv, [["x", "float"], ["y", "float"], ["out", "vec2"]]);
  assert(sample.clear, "extern stays left of the nested sine");
  for (const group of [sample.sockets, sample.wires]) {
    assert.deepEqual(new Set(group.map(([type]) => type)), new Set(["float", "vec2", "vec3", "vec4", "Image"]));
    for (const [type, color] of group) assert.equal(color, colors.get(type), type + " matches its card");
  }
  await vscode.window.showTextDocument(wave, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("undo");
  await waitFor(() => !wave.isDirty && contains(view, "0.01"), "restore original after checking value colors");
  console.log("SHADER_GRAPH_COLORS passed mixed cards, sockets, UV components and all eight wires");
};
