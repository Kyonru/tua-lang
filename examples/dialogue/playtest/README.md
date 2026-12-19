# Dialogue playtest

This example exercises a typed conversation with a conditional branch, disabled
choice, local state change, a timed wait, typed event and action, a recorded voice
cue and French localization.

Run `tua check`, `tua build`, then `lua main.lua` from its build directory.
The headless host follows the failure route and checks the same presentation
and state transitions that the editor playtest uses.

Open `src/scene.tdialogue` and choose **Tua: Playtest Dialogue**. Set starting
mock input to:

```json
{"context":{"name":"Ada","open":true},"locals":{"visits":0},"args":{}}
```

Choose `fr`, start the session and advance the greeting. The first choice is
disabled until you apply `{"visits":1}` as live locals. Choose it, finish the wait
and simulate either action outcome. The event, action request, transcript and
voice cue are visible without running game code or playing audio.

## Localization and production

Open **Tua: Show Localization Explorer** in this project, select `play.hello`
and French. Edit a translation while preserving `%{name}` and `%{visits}`. Save
the catalog and the editor's `dialogue-localization.json` review metadata.
Use **Export…** to create a recording sheet, localization interchange, or graph
for this conversation. Modify an interchange translation and import it to review
the catalog edits in the editor.
