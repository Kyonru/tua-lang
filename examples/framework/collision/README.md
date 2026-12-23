# Collision Workshop

Three rooms share a typed collision world and a 120 Hz `FixedStep` clock.

1. **Top-down** — Move around walls, enter the amber sensor and fire a fast
   projectile at the ECS target. Shots share the player's collision group.
2. **Platformer** — Jump onto the moving blue ledge. Try jumping just before
   landing or just after walking off an edge to test the controller's timing windows.
3. **Lifts** — Let the lift pick you up and carry you diagonally through the
   scanner. As it descends vertically, press **Down** once to land on the
   lower shelf. Press again to reach the floor.

```sh
tua check
tua build
love build
```

| Input | Action |
| --- | --- |
| 1 / 2 / 3 | Top-down / platformer / lifts |
| WASD / arrows | Move |
| Space | Fire in top-down mode, jump in the other rooms |
| S / Down | Drop through the current one-way platform in rooms 2 and 3 |
| F | Fire a fast projectile |
| R | Restart |
| F1 | Show bounds |
| Esc | Quit |

Chakra Petch Bold is bundled under the SIL Open Font License.
