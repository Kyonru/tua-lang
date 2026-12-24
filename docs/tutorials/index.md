---
icon: lucide/graduation-cap
---

# Tutorials

Build a complete arena game, write a playable conversation, create a 3D
courtyard, or walk on an island shaped from a height map. Each tutorial starts
with a small runnable project.

## Set up your terminal

Install the [standalone Tua CLI](../getting-started/installation.md#standalone-cli-release) and
[LÖVE 11.5](https://love2d.org/). Put both executables on your shell's `PATH`.
The VS Code extension includes a Tua binary for the editor. Install the standalone
CLI to run `tua` in these terminal examples.

On macOS or Linux, replace `/path/to/tua-bin` with the directory containing the
extracted `tua` executable:

```sh
export PATH="/path/to/tua-bin:$PATH"
```

On macOS, if you installed `love.app` in `/Applications`, add its executable
directory to the current shell:

```sh
export PATH="/Applications/love.app/Contents/MacOS:$PATH"
```

On Linux or Windows, add the directory containing `love` or `love.exe` to `PATH`
if the installer did not. The command blocks use POSIX shell syntax. On Windows,
you can run them in Git Bash with the Windows executables on `PATH`.

In the terminal where you will follow the tutorial, run:

```sh
tua --version
love --version
```

Both commands should print a version. If either says `command not found`, check
that its executable directory is on `PATH` and rerun the check in the same shell.

## Build an arena game

[Follow one evolving game](arena-game/index.md) through movement, pause menus, combat,
enemy decisions, sound, shaders, dialogue, saves and profiling. Every chapter has a
self-contained runnable checkpoint, so you can start at the beginning or inspect one
system in context.

## Your first playable dialogue

[Write a conversation with replies and custom drawing](first-dialogue.md). This short
standalone introduction needs no shooter or arena setup. Continue to the
[dialogue reference](../features/dialogue/index.md) when you need richer presentation or advanced flow.

## Move a player and route an enemy in 3D

[Build a procedural courtyard](courtyard-3d/index.md) with a walkable ramp,
a jumping character, first- and third-person views, and an enemy that reroutes
when you close a gate. Finish by importing a static Kenney crate and animating
the enemy with the imported figurine's clips.

## Walk on an island shaped from a height map

[Shape an island from a grayscale image](height-map-island.md), place its trees
and rocks in LDtk, and walk a hiker over it with a follow camera. The sea washes
up the beaches, a tree moved in LDtk moves in the running game, and large
pixels with a tilt-shift blur make the island look like a small model.

See [Quickstart](../getting-started/quickstart.md) for the first steps with Tua. Feature reference
pages cover the full APIs.
