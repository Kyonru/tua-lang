# Soundings

Guide a survey lamp across the seabed. Let the arm run on its own, then move
the pointer to take control. Click or press **Space** for a quick upward tug.
The ring shows the requested position, even outside the arm's reach.
Press **Esc** to quit.

```sh
tua check
tua build
love build
```

[main.tua](src/main.tua) runs four operations at 120 Hz. A vector spring
smooths the target, a two-bone arm reaches for it, a FABRIK chain follows
the wrist from a second socket, and a pinned `Motion.rope` carries the lamp.
[scene.tua](src/scene.tua) draws those positions. No external assets are needed.

Read the [motion guide](../../../docs/features/motion/index.md) or change `damping`
on the aim spring and `drag` on the cord to compare their effects.

## Replay

Run from the repository root with a built CLI and LÖVE on your path.
The [scenario](tests/replay.lua) checks a short click, both reach limits,
the two connections at the wrist, and recovery. Frame 46 is the guide image.

```sh
python3 scripts/love_replay.py --project examples/framework/motion \
  --tua target/debug/tua --love love --scenario examples/framework/motion/tests/replay.lua \
  --frames 260 --fps 60 --seed 71 --capture --output /tmp/motion-replay
```
