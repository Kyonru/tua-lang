# Linked dialogue documents

The harbor and lighthouse are two independently authored dialogue files that use
the same character, context, action and event modules. Both have a local `start` section.
The harbor has a choice targeting `story.lighthouse#arrival`. The lighthouse
exports `arrival` with an `@entry` declaration and provides a route back to
the harbor.

```sh
tua check
tua build
cd build
lua main.lua
```

The example follows a cross-file choice and wait, saves and restores the same
conversation in the lighthouse, checks its typed event and action identities, then returns
to the harbor. Context and locals survive the transitions.

Open either source in VS Code and choose **Tua: Show Dialogue Project** to
expand both file groups, inspect their cast and context, and navigate the
connections.
