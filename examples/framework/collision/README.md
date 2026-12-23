# Collision Workshop

Two modes demonstrate game-controlled swept axis-aligned movement, a thin wall,
sensor transitions and fast projectile hits. Ordinary objects and ECS entities
share the same typed collision world. The demo uses `FixedStep` at 120 Hz.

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
| F | Fire a fast projectile |
| R | Restart |
| F1 | Show bounds |
| Esc | Quit |

Chakra Petch Bold is bundled under the SIL Open Font License.
