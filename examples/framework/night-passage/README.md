# Night Passage

Deal seven illustrated cards, rearrange the hand and assign each card an
ability on the wheel. The cards keep their abilities when you move them.

![Night Passage with The Tide raised and Dawn selected](../../../docs/assets/examples/night-passage.png)

Run from this folder with LÖVE 11.5 installed.

```sh
tua check
tua build
love build
```

For gamepad controls, connect the controller before launching the game.
The example uses the first joystick reported by LÖVE.

| Action | Mouse | Keyboard | Gamepad |
| --- | --- | --- | --- |
| Select a card | Hover | Left or Right | D-pad left or right |
| Reorder it | Drag across the hand | A or D | X or B |
| Assign an ability | Click a sector | Q or E | Shoulder buttons |

Press **Esc** to quit. Try assigning **Gale** to the second card and moving
it to the right. Select another card, then come back to see the same glyph.

[Watch the five-second replay](../../../docs/assets/examples/night-passage.mp4)
or try reversing a resize while the wheel is still moving.

## Follow a card

1. [main.tua](src/main.tua) gives every card a stable ID and a box in a
   [fan](../../../docs/features/layout.md#fan-out-a-hand-of-cards). The wheel above
   it uses an [arc](../../../docs/features/layout.md#arrange-a-radial-menu).
2. The game checks the raised card first, then walks the remaining cards
   from front to back. [`Layout.toLocal`](../../../docs/features/layout.md#match-the-drawing-transform)
   maps the pointer into the card's current animated pose.
   It picks again only on pointer movement or a press.
3. Dragging compares the card center with the resting slots. The game
   moves the ID and its box together. Layout keeps focus on the same box.
4. [presentation.tua](src/presentation.tua) moves the hand with one spring
   and the entire wheel with one tween. It supplies the positions for drawing
   and picking. [Follow the animation](../../../docs/features/layout.md#animate-a-layout).
5. [atlas.tua](src/atlas.tua) paints the landscape images once, redraws the
   star chart on resize and draws the selected card last.

The bundled [Lora](src/fonts/lora-OFL.txt) and [Space Mono](src/fonts/spacemono-OFL.txt)
fonts use the SIL Open Font License.

## Replay

From the repository root, choose an unused output folder and the path to
your LÖVE executable. Frame 2 supplies the guide image. The first
command checks the built example on a screen stack without opening a window.
The last command records the five-second guide clip and needs FFmpeg.

```sh
lua examples/framework/night-passage/tests/presentation.lua

python3 scripts/love_replay.py --project examples/framework/night-passage \
  --scenario examples/framework/night-passage/tests/replay.lua --frames 132 --fps 30 \
  --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --capture --output target/night-passage

python3 scripts/love_replay.py --project examples/framework/night-passage \
  --scenario examples/framework/night-passage/tests/hand.lua --frames 150 --fps 30 \
  --tua target/debug/tua --love /Applications/love.app/Contents/MacOS/love \
  --video --output target/night-passage-hand
```
