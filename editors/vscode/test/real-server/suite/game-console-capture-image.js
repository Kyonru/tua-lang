"use strict";

const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const vscode = require("vscode");
const { BrowserSession } = require("../../webview/cdp");

const documentationImages = {
  "game-console-expanded.png": "game-console-failure.png",
  "game-console-event.png": "game-console-event.png",
  "game-console-saved-log.png": "game-console-saved-log.png",
};

async function captureConsoleImage(port, name) {
  const docs = process.env.TUA_LOGGING_DOCS_SCREENSHOTS;
  const other = process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS;
  if (!(docs && documentationImages[name]) && !other) return;
  await vscode.commands.executeCommand("notifications.clearAll");
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = await BrowserSession.connect(targets.find(item => item.type === "page").webSocketDebuggerUrl);
  try {
    if (other) {
      fs.mkdirSync(other, { recursive: true });
      const result = await page.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(other, name), Buffer.from(result.data, "base64"));
    }
    if (docs && documentationImages[name]) {
      // Capture the actual console panel, including its tab and controls.
      const bounds = await page.evaluate(`(() => {
        const rect = document.querySelector(".part.panel")?.getBoundingClientRect();
        return rect && { x: Math.ceil(rect.x), y: Math.ceil(rect.y),
          width: Math.floor(rect.width) - 1, height: Math.floor(rect.height) - 1 };
      })()`);
      assert(bounds?.width > 300 && bounds?.height > 150, "Game Console panel is visible");
      const result = await page.send("Page.captureScreenshot", {
        format: "png", clip: { ...bounds, scale: 1 }, captureBeyondViewport: false,
      });
      fs.mkdirSync(docs, { recursive: true });
      fs.writeFileSync(path.join(docs, documentationImages[name]), Buffer.from(result.data, "base64"));
    }
  } finally {
    page.dispose();
  }
}

module.exports = { captureConsoleImage };
