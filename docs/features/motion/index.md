---
icon: lucide/activity
---

# Motion and IK

Choose a helper by what should drive the movement. Each works in plain Lua
and LÖVE. In a Tua source file, use the names directly. Only the helpers you
use ship with your game.

| What should move? | Start here |
| --- | --- |
| A floating coin, camera shake, recoil or squash on landing | [Named effects](effects.md) |
| A camera that follows a moving target with momentum | [Springs](springs.md) |
| A custom sequence of timed property changes | [Tween](../tweening.md) |
| An elbow or knee that bends to put a hand or foot on a target | [Two-bone IK](ik.md#reach-with-an-arm) |
| A tentacle or hose with a fixed base and a target at the other end | [Chain IK](ik.md#reach-with-a-chain) |
| A loose cable, hair strand or fabric that reacts to gravity | [Strands and cloth](verlet.md) |
| Connected bodies that push other objects or collide with the ground | [Native joints](../collision/physics.md#connect-bodies-with-joints) |

## Try Soundings

[![A brass arm, a turquoise hose and a hanging lamp meet at the targeting ring in Soundings](../../assets/examples/motion-workshop.png)](../../assets/examples/motion-workshop.png)

Run the [motion workshop](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/motion)
from its directory.

```sh
tua build
love build
```

Watch the automatic sweep, then move the pointer. The ring marks your request.
Click or press **Space** to tug the arm. Move beyond its reach to see where
the wrist stops. Press **Esc** to quit.

Follow one tick in [main.tua](https://github.com/Kyonru/tua-lang/blob/main/examples/framework/motion/src/main.tua).

1. **`Motion.spring2`** moves the aim point toward the ring. An impulse gives it an upward kick.
2. **Two-bone IK** bends the brass arm toward that point.
3. **Chain IK** routes the turquoise hose from the right socket to the actual wrist.
4. **`Motion.rope`** pins the cord to that wrist and lets the lamp swing freely.

The last two steps use the wrist's solved position. Attaching the cable to
the pointer would pull it away from the arm whenever the pointer went out of reach.

For a shorter, graphics-free version, open the
[feature tour](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/motion.tua).
See the [API reference](reference.md) for signatures, defaults and limits.
