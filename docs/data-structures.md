---
icon: lucide/boxes
---

# Data structures

Tua includes two optional, typed queues for work that waits its turn. Both
work in ordinary Lua and LÖVE games, and Tua bundles each runtime only when
referenced. Use plain Lua tables for everything else.

| Structure | Order | Use it to |
| --- | --- | --- |
| [Bounded queue](bounded-queues.md) | First in, first out, up to a fixed capacity | Limit queued work per frame, such as damage events or spawn requests |
| [Priority queue](priority-queues.md) | Lowest priority first; equal priorities first in, first out | Order turns or scheduled events by time, or run a search of your own |

A bounded queue rejects new items when it is full, so the game decides what
to drop. A priority queue grows as needed and never rejects an item.

The [feature tour](https://github.com/Kyonru/tua-lang/tree/main/examples/features/src)
uses both in `bounded_queue.tua` and `priority_queue.tua`.
