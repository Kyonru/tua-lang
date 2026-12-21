"use strict";
const { LoveProjectTerminal } = require("./run-project");

// One watcher publishes completed builds; every game watches the same reload signal.
class HotReloadInstancesTerminal extends LoveProjectTerminal {
  async run() {
    const code = await this.runProcess(this.tuaCommand, ["dev", "--no-launch"]);
    if (!this.finished) {
      await Promise.all(this.children.map(child => child.close()));
      // Close the task only after the watcher and all players have exited.
      this.finish(this.playerExitCode ?? (code || 1));
    }
  }

  writeProcessLine(line, stream) {
    super.writeProcessLine(line, stream);
    if (this.finished || stream === "stderr") return;
    if (line.startsWith("dev: ready ") && !this.playersStarted) {
      this.playersStarted = true;
      void this.runInstances().then(code => { this.playerExitCode = code; })
        .finally(() => this.killActiveProcess());
    }
    if (/^changed \d+ file\(s\)$/.test(line)) {
      for (const child of this.children) if (!child.finished) child.suspendDevSourceMaps();
    }
    const reload = line.match(/^dev: sent reload (\d+) to the game$/);
    if (reload) {
      for (const child of this.children) {
        if (child.finished) continue;
        child.reconcileDevSourceMaps(Number(reload[1]));
        this.activity?.line(child.session, line);
      }
    }
    if (line === "dev: keeping the running game on its last good build") {
      for (const child of this.children) {
        if (!child.finished) child.reconcileDevSourceMaps();
        this.activity?.line(child.session, line);
      }
    }
  }
}

module.exports = { HotReloadInstancesTerminal };
