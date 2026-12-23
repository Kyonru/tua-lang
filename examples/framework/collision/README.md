# Collision Workshop

Two modes demonstrate game-controlled swept axis-aligned movement, a thin wall,
sensor transitions and fast projectile hits. Ordinary objects and ECS entities
share the same typed collision world. The demo uses `FixedStep` at 120 Hz.
In platformer mode, jump onto the first blue ledge to ride it. Press Down
to drop through. The controller supports buffered jumps and a short grace
period after leaving a ledge. Shots share the player's collision group.

```sh
tua check
tua build
love build
```

| Input | Action |
| --- | --- |
| 1 / 2 | Top-down / platformer |
| WASD / arrows | Move |
| Space | Fire in top-down mode, jump in platformer mode |
| S / Down | Drop through a one-way platform in platformer mode |
| F | Fire a fast projectile |
| R | Restart |
| F1 | Show bounds |
| Esc | Quit |

Chakra Petch Bold is bundled under the SIL Open Font License.
