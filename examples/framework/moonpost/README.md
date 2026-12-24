# Moonpost

Help an owl deliver three letters before dawn. Read the clue, choose a
postcard and press **Send**. The stamp marks the selected destination.
Hovering lifts a card so you can see it without changing your answer.

![An owl holding a letter above five illustrated destinations](../../../docs/assets/examples/moonpost.png)

## Play

From this folder with Tua and LÖVE 11.5 installed, run

```sh
tua check
tua build
love build
```

| Action | Mouse | Keyboard | Gamepad |
| --- | --- | --- | --- |
| Select a destination | Click a card | Left or Right | D-pad left or right |
| Send a letter or fly again | Click the main reply | Enter or Space | A |
| Switch clues | Click the second reply | H | Y |
| Switch English and French | Click EN or FR | L | Back |
| Open the stamp book | Click Stamps | I | X |
| Browse stamps | Scroll, then click a stamp | Arrow keys | D-pad |
| Apply a stamp | Click Use stamp | Enter or Space | A |
| Pause or close a panel | Click pause, Resume or × | Esc | Start or B |

Connect a controller before starting. The game uses the first joystick
LÖVE reports. To quit, open the pause menu and click **Quit**.

## Follow one delivery through the code

1. [letters.tua](src/letters.tua) tracks the route and the dialogue choices.
   Switch languages halfway through a clue to keep the current delivery.
2. [board.tua](src/board.tua) builds one stack for the desk, stamp book
   and pause menu. The question grows to fit the wrapped text. Try switching
   to French and shrinking the window to 820 × 600.
3. [main.tua](src/main.tua) checks the pointer against the last drawn
   card poses before moving the cards. Open the stamp book and scroll.
   The game draws only the visible cells and subtracts the panel's slide
   offset before asking the grid which stamp you clicked.
4. [illustration.tua](src/illustration.tua) draws the owl, landscapes and
   stamps with LÖVE. See the [Layout guide](../../../docs/features/layout.md#run-moonpost)
   for how to reuse this approach.

![The French stamp book with stamp 20 selected after scrolling](../../../docs/assets/examples/moonpost-stamps.png)

The bundled [Lora](src/fonts/lora-OFL.txt) and [Space Mono](src/fonts/spacemono-OFL.txt)
fonts use the SIL Open Font License.

## Verify the example

After building, run the headless checks from this folder. They cover four
window sizes, cached measurements, all 48 stamp positions and both languages.

```sh
(cd build && lua ../tests/board.lua)
```

To replay the game, run the following from the repository root. Supply the
paths to your Tua and LÖVE executables and choose a fresh output directory.
The replay clicks moving targets using their actual drawing coordinates.
Frames 2 and 24 provide the screenshots above.

```sh
python3 scripts/love_replay.py \
  --project examples/framework/moonpost \
  --scenario examples/framework/moonpost/tests/replay.lua \
  --tua target/debug/tua --love "$(command -v love)" \
  --frames 90 --fps 30 --capture --output target/moonpost
```

Use **Tua: Run with Layout Inspector**. Open the pause menu and use **Pick
in game** on Resume. The inspector follows the translated menu and clips
the stamp grid to the album viewport.

## Compare the dialogue

Run **Tua: Compare Layouts** in VS Code to compare the English dialogue at
1100 × 720 and 820 × 600 with French at 820 × 600 and a 1.6× dialogue font.
The final case deliberately overflows the note. Edit the
[cases](tests/layout-preview.json) or [setup](tests/layout-preview.lua)
to try your own constraints.

## Check layout regressions

From the Tua checkout, with `tua` and `love` on your path (or set `TUA_BIN`
and `TUA_LOVE` to absolute paths), write a baseline to a new directory.
Make an edit, then compare against that baseline in a second new directory.

```sh
node editors/vscode/scripts/layout-regression.js examples/framework/moonpost build target/moonpost-base
node editors/vscode/scripts/layout-regression.js examples/framework/moonpost build target/moonpost-after target/moonpost-base
```

Each preview starts with the pointer offscreen, no keys pressed and no
controller attached. These settings apply only to the isolated preview.

Open `index.html` to inspect the captures. `bounds.json` retains node paths,
positions, shortfalls and raw pixel hashes alongside the PNGs. `changes.json`
records previous and new bounds and whether rendered pixels changed.
Exit status 0 means recorded or matched, 1 means differences and 2 means
a capture failure. A known overflow in both runs is a match.
