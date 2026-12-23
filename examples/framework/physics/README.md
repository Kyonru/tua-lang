# Physics Workshop

A playground using stock LÖVE rigid bodies, fixtures and a distance joint.
The optional `Physics` helper registers named layers and typed owners,
collects sensor/contact events and owns the native world. The simulation uses
`FixedStep` at 120 Hz.

```sh
tua check
tua build
love build
```

| Input | Action |
| --- | --- |
| Space | Drop another ball |
| A / D or arrows | Push the pendulum |
| R | Reset the world |
| F1 | Show registered fixture bounds |
| Esc | Quit |

Chakra Petch Bold is bundled under the SIL Open Font License.
