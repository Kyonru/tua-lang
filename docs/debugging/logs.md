---
icon: lucide/terminal
---

# Game logging

See what your game is doing, find the source of a runtime error, and keep logs
from players or testers for later inspection.

[← Debugging overview](../debugging.md)

## Find game logs and runtime errors {#find-game-logs-and-runtime-errors}

Open the folder containing `tua.toml` in VS Code or VSCodium and run
**Tua: Run LOVE Project**. The **Tua Console** opens in the bottom panel
by default and captures ordinary game output, including `print()`.

Add these lines to a callback in your game, then start or restart the game.

```lua
print("Game started")
Log.info("Player ready", 100)
```

The first line is ordinary Lua output. The optional `Log` helper adds
severity, scope and source information. It works without any setup in
`.tua` and `.luau` files.

Click a message to inspect it, or use its source link to jump to the authored code.
Return to the panel anytime using **Game Logs** in the status bar or
**Tua: Open Game Console**.

## Choose a guide

<div class="grid cards" markdown>

-   :lucide-terminal: **[Use Game Console](logging/console.md)**

    ---

    Find messages, investigate failures, switch players, inspect test results
    and navigate back to source.

-   :lucide-code-2: **[Log from game code](logging/runtime.md)**

    ---

    Write messages with levels and scopes, record searchable gameplay events,
    and keep expensive debug output under control.

-   :lucide-file-text: **[Save logs and draw an overlay](logging/destinations.md)**

    ---

    Write rotating files, inspect saved sessions and display live messages
    inside the game.

-   :lucide-book-open: **[Logging reference](logging/reference.md)**

    ---

    Look up every logger method, configuration option, record field,
    capture limit and editor setting.

</div>

## Try a runtime failure {#try-a-runtime-failure}

The runnable `examples/tooling/logging` project includes a small LÖVE playground
with deliberately triggered errors, a screen overlay and rotating files.

![The logging playground displaying recent messages inside the game](../assets/editor/game-log-overlay.png)

=== "VS Code or VSCodium"

    1. Open `examples/tooling/logging` as your workspace.
    2. Run **Tua: Run LOVE Project**.
    3. Press **F** in the game to trigger the deliberate failure.
    4. Select the failure in Tua Console and choose **Open source**.

=== "Terminal"

    From the repository root, run:

    ```sh
    cd examples/tooling/logging
    tua check
    tua build
    love build
    ```

    The game window and saved files work the same way. Game output appears
    in the terminal, and you can open a saved log in Tua Console.

| Key | Action |
| --- | --- |
| S | Emit an ordinary print, scoped messages, an event and a handled error |
| B | Generate repeated events to exercise collapse and file rotation |
| F | Trigger a deliberate nil-index failure |
| C | Clear the on-screen overlay |
| Esc | Close the game and flush its log |

The failure comes from `src/failure.tua`. Change the deliberate missing
value into an initialized table.

```luau
local enemy: any = { health = 42 }
return enemy.health
```

Restart and press **F** again. The game now prints `Enemy health` with the
value `42`. In a managed Dev session, saving the module can also reload
the corrected function.

Search for `position.x` to see structured fields, press **B** to generate a
burst, or use **Open log…** to revisit the game's saved JSON Lines.

[Explore the console →](logging/console.md)

## Section links

??? info "Find a specific topic or follow an older bookmark"

    - <span id="find-a-message"></span>[Find a message](logging/console.md#find-a-message)
    - <span id="use-the-console-with-a-keyboard"></span>[Use the console with a keyboard](logging/console.md#use-the-console-with-a-keyboard)
    - <span id="investigate-a-runtime-failure"></span>[Investigate a runtime failure](logging/console.md#investigate-a-runtime-failure)
    - <span id="inspect-unit-test-output"></span>[Inspect unit test output](logging/console.md#inspect-unit-test-output)
    - <span id="log-messages-in-game-code"></span>[Log messages in game code](logging/runtime.md)
    - <span id="control-log-levels-by-scope"></span>[Control log levels by scope](logging/runtime.md#control-log-levels-by-scope)
    - <span id="record-structured-events"></span>[Record structured events](logging/runtime.md#record-structured-events)
    - <span id="write-logs-to-a-file"></span>[Write logs to a file](logging/destinations.md#write-logs-to-a-file)
    - <span id="retain-a-bounded-set-of-log-files"></span>[Retain a bounded set of log files](logging/destinations.md#retain-a-bounded-set-of-log-files)
    - <span id="inspect-saved-logs-in-game-console"></span>[Inspect saved logs in Game Console](logging/destinations.md#inspect-saved-logs-in-game-console)
    - <span id="show-recent-logs-on-screen"></span>[Show recent logs on screen](logging/destinations.md#show-recent-logs-on-screen)
