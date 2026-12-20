"use strict";

const vscode = require("vscode");

const LEVELS = new Set(["trace", "debug", "info", "warn", "error"]);

function runtimeLogEnvironment(cwd) {
  const config = vscode.workspace.getConfiguration?.("tua", cwd ? vscode.Uri?.file?.(cwd) : undefined);
  const level = config?.get?.("console.runtimeLevel", "project");
  return LEVELS.has(level) ? { TUA_LOG_LEVEL: level } : {};
}

module.exports = { runtimeLogEnvironment };
