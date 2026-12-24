# Changelog

All notable changes to Tua are documented here. Releases follow semantic
versioning and the [compatibility policy](docs/project/releases.md#compatibility-policy).

## [Unreleased]

### Added

- Script keyboard and mouse input in native LÖVE with [`tua replay`](docs/tooling/replay.md).
  Check the game's return value in Lua or typed scenarios, save PNG frames
  and optionally encode a silent video with FFmpeg.
- Arrange panels, menus and HUDs with [Layout](docs/features/layout.md).
- Run with Layout Inspector, compare native viewport and locale captures,
  and review size and spacing changes before editing source. Check literal
  layout options with `TL5013` and update individual axes or spacing.
- Explain layout sizing, virtual scroll ranges and changed creation sites
  in the development inspector.
- Use `scope:spawn(factory)` for independent lifetimes or `scope:spawnBatch`
  to share cleanup across static objects. Both roll back on failure. Map
  LDtk `EntityRef` fields with `refs` to connect placements by ID. Night Shift
  demonstrates both patterns with crates, gates and pooled ECS enemies.
- Catch misspelled settings in borrowed records with named fields and
  `[string]: nil`. Generated level types now distinguish guaranteed fields
  from optional numeric settings and links.
- Add `Motion` for named effects, independent animation groups, analytical
  springs, ropes, tails, hair, cloth and custom point constraints. Use
  `IK` for planar limbs and chains. Try both in the Soundings workshop.
- Show native joint anchors in `physics:drawDebug()` and switch between
  rigid and elastic pendulum behavior in the physics workshop.
- Add the optional `Hex` module for hexagonal grids. It measures distance,
  finds neighbors and directions, rotates cells, walks lines, rings and
  ranges, and keys cells by integer. `Hex.search` finds movement ranges and
  cheapest routes over terrain costs, and keeps its results so any route can
  be previewed without searching again. `Hex.layout` converts between cells,
  pixels and the offset coordinates of rectangular map files, and returns
  cell corners ready for `love.graphics.polygon`. Cells are plain numbers, so
  the helpers allocate nothing, and repeated searches reuse their tables.
  `Hex.visible` finds the cells a unit can see past blocking terrain, with
  symmetric sight. `Hex.edgeKey` keys the edge between two cells for walls
  and rivers, and `layout:edge` returns its ends for drawing.
  `layout:offsetBounds` gives the columns and rows on screen.
  `search:previous` gives each reached cell's step back toward the start, so
  one search from a target guides many units. `Hex.diagonal` and
  `Hex.reflect` complete the coordinate helpers. Directions, corners, lines,
  rings, rotation, reflection and offset coordinates follow Red Blob Games'
  hexagon guide, and the guides show each helper in figures drawn with it.
- Add the hex scout example: a movement range on terrain with different
  costs, route previews, and routes walked across several turns. The scout
  explores under fog of war, pays extra to cross a river except at its
  bridge, and can show the step toward the hovered cell from every explored
  cell. Each new map appears in a wave from its center, with every cell
  fading in and dropping into place, and the cells the scout uncovers appear
  in a wave from where it lands.
- Add the optional `Grid` module for square grids. `Grid.search` finds
  movement ranges and cheapest routes over terrain costs in four or eight
  directions, with a configurable diagonal cost and no squeezing past wall
  corners unless allowed. It shares its search engine with `Hex.search`. On a
  500 by 500 map it finds routes faster than `Rot.Path`, and repeated searches
  allocate nothing. `Grid.edgeKey` keys walls between orthogonal neighbors.
- Add the optional `PriorityQueue` module: a typed queue that returns the item
  with the lowest priority first, with equal priorities in the order added.
- Add the grid tactics example: three units take turns in order of time from a
  priority queue and move with eight-way movement ranges and route previews.
- Add camera lens settings to Scene3D. `camera:setResolution(height)` draws
  the scene at a low resolution with sharp square pixels while the HUD stays
  sharp. `camera:setTiltShift(settings)` blurs above and below a sharp band
  for a miniature look. `camera:setDepthOfField(settings)` blurs by distance
  from a focus depth, and a blurred foreground spreads over sharper surfaces
  behind it. The effects combine with each other and with effect stacks.
  Their runtime is bundled only when a project calls one of the three
  methods.
- Add the Scene3D island example: a small low-poly island built from
  flat-colored triangles. Walk a hiker over the terrain and onto the dock
  while the camera follows, turns and tilts around them. The hiker jumps,
  glides, climbs steep faces with limited stamina and swims, and each of
  five pieces of sea glass adds stamina for the climb to the summit. The
  movement guide shows how the controller reads its capsule contacts.
  On a gamepad, L1 and R1 turn between play and pages of lens, light, sea
  and view settings that the D-pad picks and changes. The sea page changes
  the wind, turns the swells off for the flat wash and changes the foam and
  clear depth. Change the lens and
  how much of the view stays in focus, move the sun and pull focus with a
  keyboard and mouse or a gamepad. Switch between
  four lighting profiles, or change shadow settings one at a time. The HUD
  shows the controls for the device in use, the frame time and the shadow
  passes per second. A keeper on the dock talks through a dialogue script
  and lends the hiker a motorboat. It has a throttle, a rudder that turns it
  only while water flows past, a top speed and an engine to switch off,
  floats on the swells, and leaves a foam wake.
- Add Scene3D shadow settings. `world.sun:setShadows(settings)` turns shadows
  off, changes the shadow map size, or switches to hard edges with one depth
  comparison per pixel. `world.sun:getShadows()` returns the current
  settings. `instance:setCastShadow(enabled)` leaves a model placement out of
  the shadow map.
- Add shore settings to Scene3D water. `shore = { rise, period }` draws
  stylized water from the scene depth behind the surface. The color deepens
  away from the ground, wave crests drift with the wind, and the crests
  merge into solid foam where the water meets the ground, on the beach and
  around posts and rocks alike. Shallow water shows the ground through it.
  The water moves up and down the shore, and `pond:level()` returns its
  current height. `waves = { height, length, period }` adds swells that
  travel with the wind and move the waterline unevenly along the beach;
  `pond:level(x, z)` returns their height at a point. The island's sea uses
  both, and its swimmer rides the swells. `pond:setShore(settings)` changes
  the shore settings while the game runs, and `pond:getShore()` returns
  them. A crest pattern that repeats only every 13 units, a second copy
  crossing it, and calmer and choppier stretches keep open water from
  showing repeating lines. Five swells at angles to either side of the
  wind scatter the lighter and darker water instead of lining it up in
  diagonal rows.
- Add `character:place(feet, filter?)` to Scene3D. It teleports a character's
  capsule, for example out of a vehicle, and refuses a spot where the
  capsule would overlap a solid.
- Add `Scene3D.heightmap(image, settings)`, which shapes terrain from a
  grayscale height PNG, a path or a decoded PGM, one grid corner per pixel.
  `terrace = { step, hardness, base }` turns slopes into shelves, from the
  painted slope at hardness 0 to flat shelves joined by cliffs at 1, and
  collision follows the same shelves. `field:grid()` returns a heightfield's
  origin, spacing and cell counts. The island example's ground now comes from
  a 16-bit height PNG.
- Add `Scene3D.groundMesh(field, style)`, which draws a heightfield as
  flat-colored low-poly facets for a model part. Each facet takes a color from
  its height band, the band's cliff color where it is steeper than
  `cliffAngle`, a painted PNG stretched over the map, or a speckle that picks
  the same facets on every platform. The island example's ground colors and
  trail now come from these settings and a painted PNG.
- The level importer reads PNG height maps, at 8 or 16 bits. A height map
  sets the grid's size, one pixel per corner, so the manifest can leave out
  `width` and `height`, and a grid without an `origin` is centered as
  `Scene3D.heightmap` centers it. A PNG ships beside the generated module, and
  `level.heightMap` gives its path and height range for `Scene3D.heightmap`.
  `level-info.txt` reports the lowest and highest corner heights.
- A level manifest can hold the ground's colors in the form `Scene3D.groundMesh`
  takes, and a `water` height; the game reads them as `level.ground` and
  `level.water`. With `preview`, the importer draws the level from above, each
  facet in the color the game gives it, with water tinted by depth, at the
  LDtk level's size for use as its background. A mismatched LDtk level size
  now gets an error naming the size to set.
- Add `tua level new NAME [--terrain]`, which starts a level for the level
  importer: a manifest, an LDtk project with Start, Tree and Rock objects, and
  the pipeline in `tua.toml`. `--terrain` adds a starter island height map,
  ground colors and water, and shows the island's preview behind the LDtk
  level.
- Follow the height-map island tutorial from `tua level new` to a walkable
  island: low-poly trees and rocks placed in LDtk, a hiker with a follow
  camera, trees that move while `tua dev` runs, and a pixel view with
  tilt-shift.
- A generated level module has a `placed` record with one field for each
  prefab key the manifest maps to, placed or not. `level.placed.tree` fails
  the type check when the key is misspelled, and the editor completes the
  keys. `level:placements(key)` still serves keys known only at run time.
  The module exports its `Placement` and `Placements` types.
- When a type error lists the valid table keys or string literals, such as
  input action names, it ends with the closest one, as in
  `Did you mean "jump"?`.
- Mix smooth slopes, ramps and vertical walls on one Scene3D terrain with
  `terrace.hardnessMap`, a grayscale image that gives each grid corner its
  own hardness. With hardness 1, shelves now meet at vertical walls, which
  `Scene3D.groundMesh` draws in the cliff color, every other shelf a little
  darker. `terrace.detail` sets how finely the collider follows them.
- Paint where a level's ground keeps its slope, steps up in ramps or stands
  in walls on an LDtk IntGrid layer mapped in `ldtk.terrace`, or in a
  grayscale PNG. A manifest's `terrace` block reaches the game as
  `level.terrace`, with the painted hardness baked into `hardness.png`, and
  the preview draws the same shelves with a line along each wall.
  `tua level new --terrain` adds an empty Terrain layer. A ground style can
  set `paintEdges`.
- Paint a level's ground texture in LDtk. `ldtk.paint` names Tiles layers,
  and IntGrid or Auto layers whose rules lay tiles. The importer draws their
  tiles in LDtk's order, over `ground.paint` when there is one, into the
  `ground.png` the game draws. A drawing from any image editor can be a
  tileset, and LDtk and `tua dev` reload it when it changes.
  `tua level new --terrain` adds an empty Ground layer whose rules lay path
  tiles, with edges and corners, where Path cells are painted.
- Add `pond:setTerrain(field)`, which has a water surface measure its depths,
  foam and ripples over another heightfield. Under `tua dev`, saving the
  island example's height or paint image now reshapes the running island in
  under a second, and its Terrain page changes the terraces while you play.
- Give a screen its own `controls` player or list of players. `Screens` handles
  event forwarding, polling, overlay input and cleanup on scene changes.
- Capture quick keyboard, mouse, gamepad and joystick button taps with
  `input()`. Use `controls:attach()` in `love.load` or forward individual
  events. Bind wheel directions to actions or read fractional scroll with
  `controls:wheelDelta()`. Existing games can continue polling without callbacks.
- Optional swept-AABB `Collision` and LÖVE `Physics` helpers with typed layers
  and owners, reusable query and contact outputs, sensors, collision groups,
  one-way and moving platforms, a platformer character controller, native fixture
  ownership, deferred mutation and debug drawing. Two playable workshops
  demonstrate platformer and top-down movement, fast projectiles and native
  rigid bodies.

### Changed

- Scene3D terraces follow the ground's contour lines instead of the height
  map's grid, so a shelf's edge curves with the hill and steep slopes such
  as the island's crag become stacked tiers. Heights at the height map's
  pixels are unchanged. The collider samples the terraced ground four times
  per pixel along each axis, so `field:grid()` and `field:corners` of a
  terraced field report that finer grid.
- `Scene3D.groundMesh` draws `paint` pixel by pixel in a cutout layer over
  the ground, so a trail keeps the shape it was painted with. A model draws
  the layer as one more part that casts no shadow. Set
  `paintEdges = "facet"` to color whole facets as before.
- Scene3D views are right-handed, like glTF models and LDtk maps. A camera
  that looks along −Z has +X on its right, and a straight-down view keeps
  north (−Z) at the top. A new camera looks along −Z. Earlier views mirrored
  the world, so levels, imported models and ground paint appeared flipped
  left to right. Directional sprite sheets keep their front, right, back and
  left column order. A controller that derives a camera's right vector by
  hand needs that vector's sign flipped. The 3D examples and the Courtyard
  tutorial are updated, and the island starts south of the hiker, so it
  appears as its map shows it.
- The island example's trees, rocks, cabin, dock, sea pillar, keeper,
  mooring, start and sea glass are placed in `maps/island.ldtk`, and its
  height map, ground colors and water height live in `maps/island.json`.
  Placed objects stand on the ground or rest on what is under them, and
  under `tua dev`, saving the LDtk file reshapes the running island. Each
  tree and rock shapes its lumps from its own seed.
- The island example starts terraced: its LDtk Terrain layer steps the west
  side into ramps and the east side and crag into walls, and the trail
  climbs the middle on its painted slope. The trail is painted at 16 pixels
  to a world unit. The Terrain page switches between the painted terraces,
  even ones and none, and draws the paint by pixel or by facet.
- The island example paints its ground in LDtk: a Drawing layer stamps the
  trail drawn in an image editor, and a Ground layer's rules lay path tiles
  where Path cells are painted, as on a new path down to the south beach.
- Moving, adding or removing a Scene3D model that casts no shadow no longer
  redraws the shadow map.
- Scene3D capsule and sphere queries skip solids whose bounds lie outside
  the swept volume. On the island, a capsule sweep takes about half as long,
  with the same results.
- The starter, workshops, games and Courtyard tutorial use named input
  bindings for movement. Fixed-step examples buffer quick actions until
  the next simulation tick.
- Reorganized the example projects into 3D, framework, games, LÖVE and tooling
  collections. Updated documentation, scripts and test fixtures to use the new
  paths, and added a browsable example catalog.
- Refined Beacon Run with a station deck, distinct actor silhouettes, visual
  health and cell indicators, pulse recharge, and concise screen controls.
  The game uses Chakra Petch Bold and SemiBold, plus a full-frame,
  single-pass comic-print shader.
  Its documented screenshots come from a replay that collects cells and
  stuns a drone.

### Fixed

- `tua level new` checks for overlapping output directories, preserves comments
  on empty pipeline lists and rolls back after a failed ignore-file update.
  The printed example also works for names like `end`. PNG height maps with
  equal minimum and maximum heights now report a build error.
- Scene3D blurs distant skies in orthographic views and recovers from failed
  lens and shore canvas resizes. The island tracks sea glass across LDtk edits,
  drops the hiker when support disappears and keeps the boat stable on slow frames.
- `tua dev` now runs games whose `main` ends with `return`, such as those that
  hand their state to a replay test. It puts its install call on that line,
  before the `return`, instead of refusing to start.
- Scene3D daylight models no longer show stripes of shadow on faces turned
  away from the sun. Those faces are now fully in their own shadow, with the
  shadow fading in over the last few degrees before the face turns away.

## [1.0.0] - 2026-12-22

### Release summary

Tua 1.0.0 brings standard Luau to stock LuaJIT and LÖVE games, with a shared
compiler and language server, optional game framework helpers, and visual
authoring tools. This is the first stable release of the Luau-based toolchain.
The 1.x compatibility policy covers the language, documented helper APIs,
configuration and save contracts.

#### Highlights

- Use standard Luau in both `.tua` and `.luau` files, with game-specific
  type information, completion, diagnostics and navigation shared across tools.
- Compose screens, cleanup scopes, timers, typed assets and fixed-step
  simulation. The playable Beacon Run example demonstrates how these optional
  helpers work together, from loading and dialogue to saving and packaging.
- Design GLSL effects in Shader Graph, with typed connections, reusable
  subgraphs, live previews and source-linked diagnostics.
- Write and playtest branching dialogue visually, including formatted text,
  characters, choices, recorded voice, localization and project-wide graphs.
- Explore improved state-machine, module and signal graphs. Follow task-focused
  documentation with runnable examples, screenshots and technical references.

#### Upgrade notes

Update the CLI and editor extension together. Projects upgrading from 0.12.0
that use the former Tua syntax need source conversion. Keep a project checkpoint
and the older tools for rollback, and follow the
[migration guide](https://github.com/Kyonru/tua/blob/v1.0.0/archive/luau-migration/migrate-to-luau.md). Run `tua check`,
`tua fmt --check` and `tua build`, then test the game and its saved progress.
Experimental 3D, completion features and opt-in previews remain subject to
change. See the [compatibility policy](https://github.com/Kyonru/tua/blob/v1.0.0/docs/releases.md#compatibility-policy).

### Changes

- Integrate the Luau-based compiler and retained upstream analyzer described in
  the local 1.0.0-alpha qualification below. Emit stock Lua for LÖVE and LuaJIT.
- Add the Beacon Run game, a single-helper starter, and a plain Lua framework
  example. Qualify reproducible packages and native gameplay, repeated scene
  transitions, resource cleanup and save readback. Document 1.x compatibility.
- Update the extension's development and packaging dependencies to `parse5`
  8.1.1 and `semver` 7.8.6 for the denial-of-service fixes in
  [GHSA-wp8c-jm64-5g84](https://github.com/advisories/GHSA-wp8c-jm64-5g84) and
  [GHSA-rfgr-cjwv-66j6](https://github.com/advisories/GHSA-rfgr-cjwv-66j6).

- Add `damp`, `hsvToRgb` and `rgbToHsv` to the opt-in `math` and `love.math`
  helpers. `damp` eases toward a target with the same result at any frame
  rate. The HSV conversions use LÖVE's 0–1 color components and return three
  numbers, so they allocate nothing.

- Add optional `FixedStep` simulation clocks with bounded catch-up, buffered
  input edges, interpolation, pause, reset, time scaling and skipped-time
  reporting. Reject unknown options, and keep the stack trace of an error
  raised in a tick. Include replay tests and a native example.

- Add optional typed LÖVE resource directories with lazy loading, scope-owned
  caching, incremental preload and transactional replacement. Include asset
  navigation, rename edits for member reads, diagnostics that name the fix,
  runtime inspection and a two-screen loading example.

- Add optional `Timer` groups for delayed, recurring and duration callbacks,
  sequences written as one function with `script` and `wait`, cancelable
  handles, bounded catch-up, independent pause and scene cleanup. Include a
  playable example and native dispatch benchmark.

- Let a screen leave before the next one enters. A screen with
  `leaveFirst = true` runs its `leave` hook and cleanup before `switch` or
  `reset` enters the destination, for a large level or a timer group the next
  screen also uses.

- Add the optional `Scope` module. Register cleanup functions as a level, wave
  or screen starts things, then close the scope once: cleanups run last added
  first, a failing one does not stop the others, and child scopes close with
  their parent. Each `Screens` visit now owns a scope, and `visit:child()`
  returns one for code that takes a `Scope`.

- Add the optional `Screens` module for independent typed scene stacks,
  destination arguments, pause overlays, visit-owned cleanup and explicit
  LÖVE callback forwarding. `reset` replaces the whole stack, and the press that
  changes a screen does not act again in the next one. Include a playable scene
  lifecycle example.

- Check every call of a generic function that takes a record with an optional
  callback. After one correct call, a later call in the same file could pass
  arguments of the wrong type without an error.

- Use a project's own global when it has the name of a built-in helper, such as
  `Camera = require("lib.camera")`, in every file of a typed project. It
  previously stopped the build with `TL2010`. Asset loaders such as `image` now
  also stay available in projects that write computed names to `_G`.

- Extend the dialogue authoring workflow with multi-selection, compatible
  copy/paste, localized graph previews, selected-section playtest and direct
  localization review with preserved recording and review metadata.
- Add a searchable dialogue step menu, typed action and notification payload
  editors, stable event/action identity editing and timed notification controls
  with source navigation, reorder, duplication and undo.

- Browse checked project casts in the dialogue writer, reuse imported aliases,
  create local speakers and import shared characters through validated headers.

- Select character expressions and chatter modes from the dialogue line
  inspector, preview resolved local portraits, and validate dependent settings
  when changing the speaker.

- Author recorded voice cues, locales, fallback and chatter mixing in the
  dialogue writer. Discover project cues, audition bounded local audio, and
  reuse language-specific recording associations from Localization Explorer.
  The line inspectors include a compact audio transport and direct cue selection.

- Edit dialogue document settings, typed imports and placeholder bindings in
  Flow, with project starter defaults shown alongside authored values. Set
  custom chatter profiles and hold/fade hints on individual lines.
  Open document settings directly from the dialogue panel, expand property
  groups on demand, and recover drafts when source declarations change.

- Author public dialogue entries and document identities in Flow. Navigate
  qualified connections directly between dialogues, rename linked entries
  through shared refactoring, and repair unresolved routes with source diagnostics.

- Edit choice visibility, availability, localized disabled explanations and
  shared fallback routes in Write, with a typed condition builder and checked
  source proposals.

- Create and edit terminal, wait, conditional branch and host-action sections
  directly in the dialogue writer, with typed source proposal validation.

- Assign dialogue fonts by project, document, character and rich-text style,
  with editor previews and renderer-independent font metadata.

- Display authored rich-text styles in Flow dialogue excerpts and choices.

- Edit, format, reorder and duplicate choices in the visual writer, and
  create a new connected dialogue section in the same source edit.

- Format selected rich dialogue text in the visual writing panel, including
  new-line drafts and independent nested-style toggles.

- Combine the dialogue map, screenplay reader and visual writing tools into
  one resizable workspace with a shared selected section and expandable panel.

- Refine dialogue toolbars, speaker-colored writing rows and choice editing,
  and fit entire conversations or locate a section at a readable scale.

- Duplicate dialogue sections and lines with fresh identities and retained
  metadata, and convert a section's outgoing choices into an ending.

- Drag a dialogue connector's destination badge to another section or click
  it to edit the connection, with validated source review and undo.

- Improve automatic dialogue Flow routing with converging branch layout,
  separate shortcut and return lanes, ordered incoming ports, and matching
  route numbers at destinations.

- Allow dialogue Flow connectors to be dragged, with independent bend
  adjustment, keyboard controls, per-route reset and persistent routing.

- Add the Flow section writing panel with local and imported speaker selection,
  line editing, insertion, reordering and removal through compiler-validated
  source proposals. Create another dialogue from saved project settings.

- Open dialogue previews in Flow by default, with Read still available as a
  project preference and restored view.

- Keep dialogue translation drafts during asynchronous saves, reject ambiguous
  computed catalog keys, and carry review and voice metadata through text-ID
  renames. Preserve authored playtest text and content-based session revisions,
  bound interchange exports, and use portable project spelling imports.

- Extend Localization Explorer with editable literal translations, coverage and
  reviewed-source filters, voice asset associations, recording-sheet exports,
  conflict-checked JSON interchange, and Mermaid, DOT, SVG and PNG graph exports.

- Redesign Dialogue Read as an interactive screenplay with aligned character
  portraits, serif text, clickable numbered choices and a collapsible outline.

- Add locale selection to the authored Dialogue reader and polish the playtest
  layout with dedicated conversation, setup, live state and simulated effects tabs.

- Add independent Dialogue Playtest panels using the bundled player with mock
  context and locals, runtime choices, simulated time and action outcomes,
  localized text, voice cue inspection, transcripts and source navigation.

- Add a project-wide Dialogue graph with expandable file groups, section search,
  typed contract discovery and reusable module templates. Link authored assets
  with qualified `document#entry` targets, source navigation and project-wide
  renames. Schema 11 preserves the same player across linked conversations.

- Add editable Dialogue Flow maps with workspace-persistent card positions,
  named groups, card colors and automatic layout. Preview and apply validated
  section, line and route edits with ordinary editor undo and redo. Shared
  character modules can define editor accent colors and edit them with a picker.

- Add contextual Dialogue Write formatting, live compiler-parsed draft previews,
  replayable wave and shake samples, and controls for named styles, pronunciation
  and utterance timing. A compact formatted transcript opens editors and new-item
  forms on demand, with persistent creation actions and per-item operation menus.

- Add a Preview Dialogue button to the dialogue editor toolbar.

- Add Dialogue Setup with section navigation and a persistent save bar to configure project sources, shared starter modules, localization, preview and export defaults, and optional multilingual Code Spell Checker integration with a separate project vocabulary.

- Improve dialogue syntax highlighting across editor themes, add context-aware
  directive and fixed-argument completion and help, dialogue authoring snippets,
  and opening-line excerpts and character metadata in hovers. Offer quick fixes
  for missing text identities and mistyped flow targets.

- Reorganize the documentation around task-focused guides and dedicated
  references for editor tooling, configuration, Lua interoperability,
  debugging, audio, dialogue syntax, lint rules, asset pipelines and Scene3D
  records. Preserve existing section bookmarks, add feature-tour links and
  illustrate common workflows with diagrams and current editor captures.
- Give every documentation section an icon and a clickable overview, with
  independent controls to expand its child pages.

- Refresh the Dialogue preview with a searchable section outline, character
  accents and portrait badges, styled choices and condition results, compact
  navigation, and a full-width branching Flow map with authored dialogue and
  choice text on section cards, source links and an optional reader pane.

- Use shared React Flow navigation and rendering in Dialogue, State Machine,
  Module and Signal Graph previews, retaining source-linked cards, route
  geometry and the selected viewport across refreshes.

- Make state-machine connections easier to follow with separate ports and
  routing lanes, source-state colors, and highlighted routes and endpoints.
  Give dialogue routes separate ports and role colors, and emphasize selected
  module dependencies and signal connections.

- Add a dedicated Shader Graph feature guide, with runnable workflows, node and
  stage references, real VS Code screenshots and LÖVE effect renders. The
  Preview tab also keeps its rendered image visible when settings need to scroll.

- Drag a vertex result to a matching pixel input. Review the GLSL changes before applying them and follow the named, dashed wire between stages.

- Focus or fold Vertex and Pixel regions independently in a two-stage shader.

- Edit Shader Graph connections in statements with conversions such as `float(steps)` or `mat3(a, b, c)`. `float` and `int` have cards whose input connects.
- Connect macros such as `#define MIDDLE vec2(0.5, 0.5)` and `#define EASE(a, b, t) smoothstep(a, b, t)` in the Shader Graph. A function macro has a named input for each parameter. An input that the macro repeats or skips keeps its number field and takes no wire.
- Edit Shader Graph connections around and inside `#ifdef` blocks, and in shaders with a macro that chooses a precision or has a definition in each branch. Cards in a block that the preview leaves out are dimmed and name the line that is off; turn its macro on under **Preview → Defines**.
- Edit guarded LÖVE vertex and pixel functions as typed Shader Graph nodes. Syntax view retains the original guards. A stage block can also hold that stage's helpers, externs, varyings and constants.

- Return to the visible Shader Graph when navigating back from GLSL, including when the text split is on the right.

- Manage existing Shader Graph stage wires from the Inspector or Controls: follow endpoints even when a stage is folded, reuse an equivalent varying for a second consumer, preview renames, producer changes, and single-read replacements, and confirm removal once unused.

- Extend cross-stage Shader Graph wires to `vec3` and `vec4` with explicit channels, make palette destination stages explicit, preview adding a standard `position()` entry on pixel-only shaders, and show vertex expression, declaration, pixel read, and diagnostics in **Code Preview** on a selected stage wire.

- Preview rendered shader values in Shader Graph. **Pixel Color** shows the finished shader, and the eye button on any pixel-stage card previews its value, drawn with WebGL from the same GLES program LÖVE 11.5 compiles. Branch and loop values are labeled, and NaN or infinite values paint magenta. A **Preview** tab follows the selection or a pinned card and sets the sprite, tint, blend mode, filter, target, channel, `time` and runtime inputs without editing GLSL. Runtime inputs start from literal `shader:send` calls in game code, can be saved as named test sets in the layout file, and copy as Lua. Color inputs get a swatch, `Image` inputs and the sprite can use project images, values inside helper functions preview at their first call or a chosen call site, user `#ifdef` blocks can be previewed with checked defines (previews always define `TUA_PREVIEW`), and **Save image…** writes the exact pixels a LÖVE Canvas would hold. Drag a number sideways on a card, in Controls or in a preset to see previews follow before releasing writes one GLSL edit. Color swatches preview the same way while their picker is open. Previews are checked against stock LÖVE for every example shader, preset and blend mode.

- Keep Shader Graph's stages, wires and previews in shaders that also use `#define`, `#ifdef` or other directives. Previously one `#define` beside `#ifdef VERTEX` or `#ifdef PIXEL` hid them all. The **Preview** tab explains when it cannot read a `position()`. When a directive keeps connections in GLSL, the inspector names its line. A `#` inside a comment no longer counts. Macros that stand for one number, such as `#define PI 3.14159`, leave connections editable: drag the macro to an input, or change its number in **Controls**.

- Preview `position()` values in Shader Graph on a 16 × 16 mesh. **Vertex Position** shows the shape the shader makes, and selecting a stage wire shows its value at each vertex beside what the pixel stage reads. A **Mesh** setting in the **Preview** tab compares grids with a sprite's 4 corners.

- See in Shader Graph's **Preview** tab why a shader can look different in the game. Notes name the line of a variable that is read before it has a value, an index past the end of an array, and a division by an input that is 0. **Set starting value** fixes the first kind.

- Fix shaders for mobile and web from Shader Graph's **Preview** tab. **Fix for mobile and web…** writes out the whole-number conversions that desktop LÖVE makes by itself, such as `x * 2.0`. It shows each changed line and checks the result before you apply it, and the desktop picture stays the same.

- Keep Shader Graph previews fast and safe for large shaders. Showing every value of a shader with nested helpers could take over 40 seconds to compile and now takes about two. Endless loops in `glsl3` shaders stop in previews too, and **Refresh now** recovers after a GPU reset. Shaders with only `position()` draw even when they declare attributes outside `#ifdef VERTEX`, and the **Preview** tab lets you choose which canvas of `void effect()` to see and explains inputs that a sprite cannot supply.

- Type with less delay in GLSL while Shader Graph is open, mostly in large shaders, with several previews on screen, or in two splits. A thumbnail says **Updating…** only when its new picture takes longer than a moment.

- Pick a color on more Shader Graph cards: `vec3(1.0)`, whole numbers such as `vec3(1, 0, 0)`, and a written color with a calculated alpha, such as `vec4(0.0, 0.0, 0.0, shade)`. Every `vec3` and `vec4` input in the **Preview** tab has a swatch too.

- Keep a Shader Graph **Float Constant** on the canvas after you connect it. It is written as a variable instead of disappearing into the other card. Vector inputs are named after the components they fill, so `vec4(color.rgb, 1.0)` shows **XYZ** and **W** instead of **A** and **B**.

- Make a number input move in the Shader Graph **Preview** tab: time, a sine wave, there and back, a loop or on and off, with the `Tween.easing` curves. **Copy as Lua** writes the same motion for your game.

- Start from eight more Shader Graph presets: **Blur**, **Directional Blur**, **CRT Screen**, **Light Rays**, **Four Colors**, **Normal Map Light**, **Image Distort** and **Image Palette**. Previews draw a sample image for a normal map, distortion map, palette or noise input until you choose one.

- Use Shader Graph effects on one frame of a sprite sheet with the **Sprite UV** and **Sheet UV** nodes. Add the **Sprite quad** parameter to see the Lua that sends the frame. Previews fill it in from **Scene → Quad**.

- See in the Shader Graph **Preview** tab when a shader ignores `love.graphics.setColor`, and add the color with one click.

- Add the **Card Foil**, **Film Grain**, **Tilt Shift**, **Sharpen** and **Color Blind View** Shader Graph presets.
- Add the **Curved UV**, **Scanlines**, **Normal Light** and **Distortion UV** Shader Graph nodes, the parts of the CRT, light and distortion presets.
- The Shader Graph Preview tab suggests `love_ScreenSize.xy` when the game sends a `vec2` that only holds the screen size.
- Fix a Shader Graph removal preview that could refuse to apply ("Preview the removal again") when it opened right after another removal preview was cancelled.
- Make bright parts of your game glow with the **Bloom** Shader Graph preset. The preview shows the finished glow or each draw, and **Copy as Lua** includes the Canvas code.
- Fix false "ambiguous" type errors on LÖVE calls that leave out optional arguments, such as `setBlendMode("add")`, `newSpriteBatch(image)`, `newMesh(3)` and `setCanvas(canvas, 1)`. `newMesh(count, texture)` and `ImageData:encode(path)`, which LÖVE 11 no longer accepts, are now reported.

- Show more shaders in Shader Graph previews, and show what they do right away. Previews start with a sample picture and sample input values instead of a white square and zeros; **Reset to zero** shows what LÖVE draws before the game sends anything. Shaders that only desktop LÖVE accepts, such as ones with whole numbers in `float` math, extern defaults or loops that end at an input, now draw with a note about mobile and web. `sampler2D` parameters, `void effect()` and shaders with only `position()` have previews too. The **Preview** tab says when a result is one color everywhere, marks the last picture while GLSL is incomplete and shows errors in place of the image. Cards use literal `shader:send` values before the tab opens.

- Preview values inside Shader Graph helpers that both stages share. Opening a helper from a call shows that call on its cards and in the **Preview** tab, also through nested helpers. Helpers called inside `effect()`'s `return` now show their value instead of the no-value pattern.

- Preview one frame of a sprite sheet, a chosen sprite size, and repeated or mirrored images with the new **Quad**, **Size** and **Wrap** settings in Shader Graph's **Preview** tab. They match `love.graphics.newQuad`, the draw's scale and `Image:setWrap`. Buttons in that tab also keep their text on one line in narrow panels.

- Keep the Shader Graph Inspector's preset fields, their focus and an open color picker when the Inspector redraws for the same source. A late redraw could replace the field being edited. Pressing Enter on a card also moves into the Inspector again after Controls or Preview has been opened.

- Keep a Shader Graph palette drag when an edit refreshes the graph between pressing a node and moving it. The drag used to be lost without a message.

- Drag Shader Graph palette items onto the canvas with the pointer instead of the operating system's drag session, so drops work reliably in every editor host. The cursor shows whether a spot accepts the node, Escape cancels, and a drop that cannot land explains why. The palette now opens from an icon-only button.

- Restyle Shader Graph dialogs to match the node cards: rounded, solid surfaces over a dimmed canvas, rounded controls, a secondary Cancel and one primary action per dialog.

- Show Shader Graph messages as a dismissible toast at the bottom of the canvas instead of a toolbar row that pushed the graph down. Hover or focus keeps a message open; Escape or × dismisses it. Incomplete or partial graphs keep a short label in the toolbar and a toast that stays until the shader recovers. Each toast is marked as info, success, warning or error with its own icon and color, and errors are announced immediately. Toasts never block the canvas: clicks pass through everywhere except ×.

- Make Shader Graph stage edits keyboard-complete: **Select wire** in Controls, announce the stage when arrow keys cross it, open the side panel for a review started while it is closed, and keep focus on **Apply**. Replacing one varying read now requires a value of exactly the varying's type, and a write such as `meshUV = pos.xy;` reopens as a traceable producer.

- Pass a float or vec2 from a vertex shader to a compatible pixel input. Preview the three GLSL changes and undo them together.

- Inspect varying declarations, vertex writes and pixel reads in Shader Graph Controls. Follow references in either direction as you edit GLSL.

- Keep a new Inline Macro Here preview active if an older dialog finishes closing after a shader edit.

- Preview and transfer selected Shader Graph consumers together. An invalid input stops the entire edit.

- Swap two compatible shader inputs in one edit, with guards for expressions that may have side effects.

- Replace a typed shader calculation in place with a preview of every mapped input and output.

- Mark an output in Shader Graph and finish the connection at a distant input by keyboard or pointer.

- Fold a long shader wire into named endpoints and jump between its producer and individual uses.

- Bend individual Shader Graph wires with the pointer or keyboard and drop nodes on either segment.

- Group Shader Graph cards in labeled, movable and resizable frames. Removing a frame keeps its cards.

- Arrange, align and evenly space selected Shader Graph cards without moving other cards.

- Open offline Shader Graph examples from the palette, Inspector or Presets.
  See typed ports, units, valid stages and a GLSL expression without adding a node.

- Search the Shader Graph palette and compatible connections by intent.
  Type “linear interpolation” and press Tab to complete the query to Lerp.

- Isolate a traced Shader Graph branch in one split with **I**. Show all
  restores the selection, stepped wire and camera.

- Restore each Shader Graph split’s pan and zoom when reopening a shader
  in the same workspace and editor columns.

- Show the validator, stage and affected targets on Shader Graph errors.
  Copy raw compiler lines from the Inspector. Drafts with missing or stale
  inputs show separate repair hints.

- Keep Shader Graph labels and descriptions on ports, operations and linked
  calls when editing a subgraph interface or adding an instance. Notes also
  survive graph edits to local names, extern names and control values.

- Preserve the selected Shader Graph call’s label and description when
  detaching it. Private helpers inherit independent copies of node details,
  including those in nested dependencies.

- Keep saved Shader Graph labels and descriptions on extracted operations,
  nested inputs and multiple results in the new subgraph.

- Preserve custom labels and descriptions when duplicating Shader Graph
  nodes or pasting them from the clipboard. Each copy can be edited independently.

- Keep saved Shader Graph labels and descriptions when connecting drafts,
  including upstream cards, named results and confirmed connection previews.

- Rename local shader results, name numeric drafts and preview supported
  extern renames from the Shader Graph Inspector.

- Label Shader Graph cards and add searchable descriptions in the Inspector.
  Click a card’s speech bubble to open its note. Project notes are saved in
  the optional graph layout and leave shader source unchanged.

- Find existing Shader Graph cards with Cmd/Ctrl+F. Cycle through matches,
  open their GLSL ranges, or press Escape to restore the previous view.

- Try the graph-authored `love build --astronaut` scene. Large graphs with named results arrange shared calculations in columns.

- Start a pass-through fragment from an empty Shader Graph or its Fragment Output palette entry.

- Name a draft result on its card and rename a saved local with its resolved reads in one undo step.

- Wire vector components directly from drafts and calculations, including RGB and alpha from a sampled sprite. Added Lerp Vec3 and RGB + Alpha.

- Shader Graph follows unchanged local vectors through parentheses and connects component reads to the calculation that produced them.

- Try independent Wave instances in `love build --presets`.

- Edit and reset a single preset instance in the Inspector, including vector, RGBA and texture inputs.

- Place pixel presets as drafts, wrap a sample, preview Vertex Wave insertion or confirm before replacing unsaved GLSL.

- Use scrolling noise for water presets, gate masked displacement by alpha and expose a separate noiseTexture image and both widths.

- Animate Quaternion UV Rotate, Symmetry Kaleidoscope and Truchet Tiles with time. Checker Flash and Voronoi Energy now work without a time binding.

- Build layered color, CIELAB, print, one-pixel circle and signed-distance presets from reusable graph operations.

- Add screen-relative effects, typed UV controls and a Vertex Wave preset with a pass-through pixel stage.

- Share typed shader preset recipes between standalone GLSL and layered calls. Wave now bends both axes, Posterize floors steps, and Hit Flash accepts RGBA.

- Try the animated `love build --eclipse` example and edit the moon radius in Shader Graph.

- Combine signed distances with independent union, intersection and A-minus-B outputs on hard and smooth Boolean nodes.

- Add signed distance fields for lines, circles, rectangles and polygons, with filtered fill and strip masks.

- Add eight Pixel Perfect masks for single pixels, grids, lines, circles and polygons.

- Explore animated wave masks and dot spacing with the `love build --print` shader example.

- Add monochrome and RGB halftone screens with separate channel orientations and preserved alpha.

- Add six Pattern nodes with filtered wave bands, offset dots, spirals and whirls.

- Add seven Noise nodes, including independent Truchet tile coordinates, variant indices and arc masks.

- Try seeded sprite backgrounds and quaternion rotation with `love build --tiles` in the feature tour.

- Edit numeric vector defaults directly on shader drafts and in the Inspector. Copy and paste keep the components together.

- Add five seeded Random nodes with integer ranges, circle and sphere sampling, unit rotations and paired RGB and HSV outputs.

- Add reflection, rotational symmetry and four tile patterns with independent coordinates, cell indices and centers.

- Add eight quaternion nodes with degree conversions, separate angle and axis wires and shortest-path interpolation.

- Add seven complex-number operations with signed vec2 values and guards at zero.

- Keep catalog nodes such as Pixelate in their own palette family when a preset shares the helper name.

- Keep sampler outputs connectable when the graph reloads an exact built-in shader helper with Image arguments.

- Explore UV rotation, billboard projection and sprite opacity with `love build --billboard` in the feature tour.

- Add seven Fake 3D nodes for projected sprites, parallax, depth lighting, shadows and atlas layers.

- Add fifteen pixel effects including derivative-based outlines, water distortion and chromatic aberration.

- Add six UV transforms with texture coordinate defaults and separate Flip X, Y and XY wires.

- Multi-output color cards keep labels clear of their inputs and fold temporary output declarations in compact view.

- Run the masked hue-shift example with `love build --colors` after building `examples/features`.

- Add eleven Composite nodes for straight-alpha compositing, layer blends, masks, ramps and palette swaps.

- Add Lab Convert, Lab Complementary, Lab Split Scheme and Lab Dual Scheme with independently connectable results.

- Shader Graph adds eleven Color operations with typed inputs and reusable GLSL helpers.

- Negative values work after compact subtraction in Controls and on cards.
  Editing `uv.x-0.5` to use `-0.7` produces `uv.x- -0.7`.

- Trace shortcuts keep working after clicking **Frame selected branch**.

- Search from an output socket to choose any compatible operand by
  keyboard, including **Subtract → B** and **Divide → B**. New operations
  from the socket menu leave existing cards clear.

- Copy and Duplicate keep folded UV channels wired to the shared shader
  parameter, including when you select the parameter with its consumers.

- Changing a subgraph control type requires explicit replacement for
  each affected port before a preview can reset call-site overrides.

- Run the built feature tour with `love build --wave` to see ShaderScan
  animate a textured image and compare wave edits.

- Framing a branch in a narrow Shader Graph split keeps Restore view
  and the canvas tools clear of the palette buttons.

- Left and Right follow visible Shader Graph wires through folded locals
  and return along the same branch at a fork.

- Moving a connected draft onto a GLSL wire keeps the original Screen
  Size channel connected to its previous consumers.

- Wire insertion checks the shader stage of retained inputs before
  highlighting or changing a draft connection.

- **Show uses**, Rename and Demote now recognize boolean externs used
  directly in an `if` condition.

- Shader Graph can rename or demote an exposed value used as a single
  argument, such as `sin(level)`.

- Shader Graph now applies rapid inline field edits in order and stops
  queued changes when the underlying GLSL changes unexpectedly.

- Rapid color choices in Shader Graph Controls now keep the final RGB
  selection, preserving alpha and unchanged HDR channels.

- Shader Graph stops tracing and reusing a helper output after a possible
  write to its local, including writes through parentheses or vector fields.
  Reading a component still allows the original vector to be connected.

- Frame a selected Shader Graph branch with **F** or choose **Frame branch**
  on Code Preview to follow a specific use of a value. **Shift+F** restores
  the previous view.

- Preview the operation and receiving input before dropping a Shader Graph
  card onto a wire. Hold **Alt** (**Option** on macOS) while moving a canvas
  card to keep its connections intact.

- Select a Shader Graph card to highlight what feeds it and where its output
  goes. Step through individual wires with `[` and `]` without moving the canvas.

- Group Shader Graph Controls into collapsible runtime inputs, local defaults
  and textures. Find bindings by name, type, value or line and use **Show uses**
  to jump to individual GLSL references. The Controls panel stays visible in
  narrow splits.

- Drag a Shader Graph output to empty canvas to search compatible nodes
  and connect the chosen input in one step. Escape cancels the picker.

- Follow values through Shader Graph cards, sockets and wires with distinct
  colors for scalar numbers, `vec2`, `vec3` and `vec4`. The palette and
  Inspector use the same colors in dark, light and high-contrast themes.

- Keep Shader Graph externs to the left of their consumers when a later
  expression moves a local initializer into another column.

- Drop Shader Parameters, LÖVE inputs and palette operations directly onto
  compatible input sockets or their labels. Choose a channel when several
  outputs fit. Each GLSL change takes one undo step.

- Restore dragged Shader Graph cards when Escape, focus loss or a shader edit
  cancels a drop. Releasing the pointer no longer saves an accidental move.

- Skip the unread uniform warning (`TL2014`) for `send` and `sendColor`
  guarded by a matching `Shader:hasUniform` check. Unknown names and
  incompatible values still produce errors.

- Drag named shader inputs, externs and uniforms from **Shader Parameters**
  in the Shader Graph palette. Placing an input reuses its declaration and
  leaves the GLSL untouched. The list follows unsaved edits and function scope.

- Remove the blue boxes around Shader Graph palette rows and toolbar buttons
  while retaining keyboard focus outlines and high-contrast borders.

- Installing Tua no longer adds Indigo Carbon to the color theme picker. Use
  **Tua: Install or Use Indigo Carbon Theme** to install it offline, with a
  separate choice to switch themes. Existing users of the bundled theme can
  choose **Install and Use** once after upgrading.

- Keep the Shader Graph canvas and controls in sync with the VS Code theme
  and improve wire contrast in light and high-contrast views.

- Choose **Focus selection** in a zoomed-out Shader Graph to center the node
  at 100%. Tight splits make room for the node by closing the docked palette
  when you focus a selection or place a draft.

- Hide connections that would create a cycle or carry a vertex-only or
  fragment-only value through a chain into the wrong shader stage.

- Keep the original channel connected to a draft’s former consumers after
  a wire insertion. Refuse moves that could change that source.

- Keep saved Shader Graph positions and collapsed nodes stable across
  whitespace changes and edits to neighboring statements.

- Keep distinct call arguments when creating a subgraph control. Choose
  **Replace values** to apply its default to existing literals.

- Catch reserved helper parameters, locals and LÖVE-provided names such as
  `MainTex` before applying a Shader Graph edit.

- Copy, duplicate and paste shader values such as `0.5f` and `0.5F` without
  changing their original GLSL.

- Tab between Shader Graph vector components without losing focus or
  dropping rapid changes. A newer source edit stops the queued changes.

- Fix reversed and small input ranges in Remap. Equal input bounds now
  return the lower output endpoint (Out Min).

- Keep arithmetic and vector channels grouped in Shader Graph Code Preview
  so composed expressions match the connected GLSL.

- Refuse a wire when an intervening write could change the value it carries.

- Keep helper calls that can discard pixels or write output parameters when
  using Shader Graph Delete or Cut.

- Drag a Shader Graph node by its title onto a matching wire. Move a math
  operation between branches in one undo step, or insert an existing draft
  with its settings intact.

- Drop **Sine**, **Cosine** and other matching palette nodes onto a shader
  wire to connect both sides in one undo step. The chosen branch keeps its
  local names and channels. Operations inserted on draft wires stay drafts.

- Drop **Code Preview** from the Shader Graph palette onto a wire to see
  the GLSL up to that point. Drag its header to inspect another branch.
  You can also wire **In** and **Out** manually to pass through the same
  type and channel. Removing the preview preserves the connection.

- Keep macOS window restoration prompts from blocking Tua's temporary
  LÖVE shader validator after an interrupted check.

- Find LÖVE shader inputs by name, GLSL spelling or stage in the Shader Graph
  palette. Wire width, height or both from one **Screen Size** card, and use
  LÖVE's matrices and vertex attributes without creating externs.

- Follow pixel shader coordinates from a single **vec2** card through
  unchanged local names to their consumers. Drag **X**, **Y** or the whole
  vector to an input. Expand **Locals** to wire the named values directly.

- Simplify Shader Graph by showing local types and result names on cards.
  The toolbar counts the displayed cards. **Syntax** keeps the full GLSL tree
  available, including comments and declarations.

- Keep the receiving node in view when wiring Split Vec2 from the Inspector.
  Show the connected channel on the wire's destination and allow splits
  on checked helper inputs.

- Extract GLSL subgraphs with typed inputs and multiple results. Preview
  custom functions and interface edits, add linked instances, follow nested
  calls and detach a private helper chain while keeping externs shared.

- Edit vectors, RGB, alpha, booleans and numeric masks in Shader Graph.
  Resize **Inspector → Controls**, expose shared values as externs, preview
  renames and demotions, and choose project images for game binding snippets.

- Preview Shader Graph deletions, cuts and disconnections before editing GLSL.
  Delete draft selections and wires directly.

- Copy and duplicate wired Shader Graph selections as drafts. Repair missing
  inputs when moving operations between functions or shaders.

- Box-select Shader Graph nodes, extend selections with Shift and move a
  group with the mouse or keyboard. Hold Space to pan.

- Collapse sections in the Shader Graph Inspector, open port menus and reset
  a node's position. Inspect source lines and diagnostics together, reset an
  unapplied edit and edit draft float inputs.

- Group Shader Graph tools by task and switch to compact icons in narrow
  editor splits. Clear shader has a separate trash button and confirmation.
  Filter the node palette by **Nodes** or **Effects** without losing your search.

- Connect typed Shader Graph drafts, split and recombine vector channels,
  share a computed result, and edit pixel and vertex inputs. Click a socket
  or press Enter to find compatible ports and preview a conversion or blend.

- Place Sine, Cosine and Float Constant drafts on the Shader Graph canvas,
  edit values on the cards and wire them into the shared GLSL document.
  Pin a Code Preview node or let it follow the selected expression.
- Add Shader Graph in VS Code for editable LÖVE GLSL files. Open it from a
  resolved shader path, edit alongside the source, inspect compiler diagnostics,
  and preview an eligible macro expansion. Edit numbers and booleans on the
  cards, then drag wires between matching ports to share a GLSL constant.
  Search the node palette with Shift+A, drag operations onto float inputs,
  and extract, edit, and reuse GLSL functions as subgraphs. Built-in cards
  have named ports and inline numeric arguments. Simple extern declarations
  appear once and feed their uses through wires. Preview 36 presets, apply a
  pixel effect to a selected Texel, or replace the shader in one undoable edit.
  Shared layout stays separate from game output.

- Default to Luau for both `.tua` and `.luau` in projects and in standalone
  editing, checking, and formatting. Existing `language = "luau"` settings
  remain valid. Plain `.lua` files use stock Lua.

## [1.0.0-alpha] - 2026-12-14

This was a local qualification build before the first public 1.0 release.

### Release summary

Tua 1.0.0-alpha brings standard Luau to new and adopted Tua projects.
Both `.tua` and `.luau` use the upstream Luau parser and type checker.
The compiler emits ordinary Lua that runs in stock LÖVE and LuaJIT, and
the extension uses the same project analysis as the CLI, API, and MCP.
The alpha includes the migrated examples and tutorials so projects can
try the full workflow from editing and checking through packaging and
debugging.

#### Highlights

- Mix `.tua` and `.luau` files in a project and use upstream Luau types,
  narrowing, generics, and editor queries.
- Keep inferred ECS callback parameters, Signal payloads, Store watchers,
  Save contracts, and shader uniforms across imports and unsaved edits.
- Build and run games with stock LÖVE, including hot reload, source-mapped
  debugging, and the runtime profiler.

#### Upgrade notes

Update the CLI and editor extension together. Keep the 0.12.0 tools and a
checkpoint of your original project for rollback. Projects using legacy
classes, enums, array syntax, or default arguments need source conversion
before upgrading. The [archived migration guide](archive/luau-migration/migrate-to-luau.md)
covers the conversion planner and verification steps.

### Luau migration

- Use standard Luau for both typed source suffixes in new and adopted projects,
  using a retained upstream checker and stock Lua/LÖVE-compatible emitted
  source. Preserve precise source-aware game-domain inference and runtime
  dependency inclusion. `tua init` writes `language = "luau"` for a fresh
  project and preserves existing project language selections.
- Add a read-only legacy conversion report, reviewable standard Luau patches,
  canonical module paths, exact source-backed lowering and shared editor
  analysis. See the migration plan for adoption and compatibility details.
- Retire the former grammar, type solver, lowering and editor engine. The
  compiler, CLI, language server, API, and MCP share the retained Luau
  frontend and Tua's game-domain extensions.
- Existing projects using Tua's former class, enum, array or default-argument
  syntax need source migration. Keep a checkpoint of the original source and
  configuration with the 0.12.0 CLI and extension for rollback. The
  [archived migration guide](archive/luau-migration/migrate-to-luau.md) covers
  source conversion and the pinned independent conversion planner.

### Editor and examples

- Prepare the pinned Luau libraries automatically for local VSIX packaging,
  and include the native notices and SBOM with the bundled compiler.
- Show an interactive stack sample heatmap in LÖVE performance captures, with
  full stack details and links to Tua source.
- Show per-frame LÖVE presentation timing in the performance profiler.
- Split the dialogue guide into focused chapters and add a complete dialect,
  rich-text tag and named-style reference, including formatting toolbar guidance.
- Allow `SceneWorld`, `SceneCharacter`, `SceneCapsuleContact`, `ScenePoint`,
  `SceneMeshAsset`, `SceneMeshPose`, and `SceneMeshVertex` in Tua annotations.
- Import glTF models with optional identity base-color UV transforms, including
  the original Kenney GLBs in the courtyard tutorial.

## [0.12.0] - 2026-11-27

### Release summary

Tua 0.12.0 adds an end-to-end typed dialogue workflow and replaces authored
source formatting with a shared StyLua-based engine. Dialogue scripts now cover
typed characters, conditions, localization, rich text, actions, events,
checkpoints, history and source-linked editor previews while keeping rendering,
input and game-specific handlers in the host. New cumulative arena tutorials
show these systems alongside ECS combat, audio, shaders, saving and profiling.
The formatter produces stable, readable output across CLI and editor actions,
preserves comments and LuaJIT syntax, and validates partial edits before applying
them. Parser and editor infrastructure also move to full_moon 3.0, improve
overlay freshness and harden slow first-launch behavior.

#### Highlights

- Author, validate, navigate, preview and run typed `.tdialogue` conversations,
  including localization, rich presentation, async actions and durable saves.
- Format Tua and explicit Lua files with stable shared StyLua defaults, guarded
  range/on-type edits and LuaJIT-aware validation.
- Learn larger game workflows through eight cumulative arena checkpoints with
  native replay, runtime checks and profiling guidance.
- Use richer dialogue previews, conversation maps and bounded runtime-inspector
  samples without exposing private text or payloads.
- Build on full_moon 3.0 with stricter protocol validation and refreshed editor
  packaging dependencies.

#### Upgrade notes

Update the CLI/server and extension together. The new formatter intentionally
changes layout and quote choices; run `tua fmt --check`, then review formatting
diffs before applying them. Protocol requirements containing method bodies or
trailing executable statements now report errors instead of silently erasing
those statements; move implementations into conforming classes. Dialogue is
additive and requires no migration for projects that do not use `.tdialogue`.
No `tua.toml` migration is required.

- Format explicit `.lua` files with the LuaJIT dialect, including number suffixes,
  hexadecimal floats and labels. Full, range and on-type edits share the same
  dialect validation; `.tua` syntax restrictions remain unchanged.

- Keep table-key comments after their keys, allowing quoted keys to format
  without weakening string/comment preservation checks.

- Preserve comments after named table keys when formatting, including one-token
  nodes with both leading and trailing comments.

- Keep the vendored formatter parser buildable without optional dialect features,
  and check plain Lua alongside the Tua-enabled formatter in CI.

- Validate partial formatter edits against the original program before returning
  them, preventing on-type formatting from dropping statements moved between lines.

- Choose table layouts from formatted contents rather than input spacing,
  keeping nested tables and call arguments stable after one pass.

- Keep nested table widths stable after formatting by excluding leading
  indentation from width estimates.

- Expand parent tables with nested callbacks in the first formatting pass,
  avoiding a second-pass assignment layout change.

- Allow up to 30 seconds for the editor server version probe so a fresh install
  is not rejected during a slow first launch; failed probes remain bounded.

- Keep fast diagnostics off the LSP coordinator in large projects and abandon
  internal analysis jobs during shutdown, so editor requests and restarts stay
  responsive while project diagnostics are running.

- Preserve the dedicated inline-completion lane when background inlay and
  diagnostic requests are saturated, avoiding intermittent capacity errors
  while typing in large projects.

- Reuse bounded module-export results across deep dependency chains without
  treating the recursion safety limit as a cycle, avoiding repeated project
  inference during cold navigation and diagnostics.

- Replace Tua source formatting with a shared StyLua-based formatter that retains
  authored Tua syntax. Defaults use two spaces, width 100 and `auto-double` quotes;
  existing `preserve`, `double` and `single` policies remain available. Avoid
  repeated source-prefix scans when validating expanded multiline output.

- Reject method bodies and trailing executable code in protocol requirements
  instead of silently erasing them as part of a return annotation. Implement
  protocol methods in conforming classes.

- Upgrade full_moon from 2.2 to 3.0 and adapt shared AST consumers to its boxed
  nodes, retaining Tua's existing syntax and Lua/LuaJIT output contract. Refresh
  compatible Rust dependencies in the main and fuzz workspaces, and update the
  VS Code packaging tools (`vsce` 4.1.1 and `ovsx` 1.4.0).

- Reuse existing dialogue source tabs when navigating from previews, keeping
  preview and source in separate editor groups without duplicate source tabs.

- Add compiler-backed rich dialogue selection formatting, with persistent native
  title-bar icon toggles and a right-click menu in VS Code/VSCodium. Disabled and
  active states follow the selection; full-span styles toggle independently,
  preserving dialogue boundaries, placeholders, escapes and single-step undo.

- Add dialogue-reader portraits from authored character/expression declarations and
  compiler-owned rich-text runs, including safe mock substitution. Local raster
  loading is bounded; game portrait IDs can use an explicit editor-only mapping.

- Rework dialogue previews into theme-aware speech-bubble readers with clickable
  branches, bounded back/history navigation, synchronized Read/Flow selection and
  collapsible mock-condition controls. Game handlers remain outside the preview.

- Consolidate standalone character, pause, save and enemy-wave tutorials into the arena
  series, retaining old URL landing pages and example projects. Keep the standalone
  first-dialogue tutorial as the short independent introduction.

- Run clean-copy arena tutorial qualification on Linux CI with explicit LuaJIT selection
  and retained diagnostic artifacts; expose the same headless gate through Make.

- Qualify all eight arena tutorial checkpoints from clean source copies; add a repeatable
  path check, finish chapter navigation and clarify shared save ownership and prerequisites.

- Add the arena profiling chapter with bounded waves, existing inspector/profiler workflows,
  differential checks and paired timing/allocation probes; document the limited CPU result.

- Add the cumulative arena save chapter: cleared-wave checkpoints, persistent preferences,
  historical validation, explicit recovery/reset and two-process LÖVE qualification.

- Add the arena conversation/localization chapter with shared characters, English/French
  catalogs, modal input ownership and locale refresh without repeated wave effects.

- Add an arena shader chapter with split GLSL, candidate initialization, preload/retry,
  last-good fallback and native GPU pixel/scope/failure verification.

- Add enemy ground shadows and an arena audio chapter with typed cues/buses, music
  scenes, independent gains, mute and native transport/cleanup verification.

- Add the arena tutorial chapter on typed ECS behavior runners, patrol/chase/attack,
  moving-target projectile sweeps, player health and restartable game over.

- Extend the cumulative arena tutorial with fixed-step aimed projectiles, live ECS
  enemy waves, bounded pooling and feedback-independent hit outcomes.

- Start the cumulative arena-game tutorial with a runnable character, camera and
  title/pause/restart checkpoint, plus lifecycle and native replay verification.

- Add an enemy-wave tutorial with live ECS health, explicit wave boundaries,
  optional bounded defeat rings and native LÖVE lifecycle verification.

- Add a save/resume tutorial with typed historical migration, UI-isolated autosave,
  confirmed reset, explicit recovery and two-process persistence verification.

- Add a game-flow tutorial and extend the pause/input example with typed title,
  playing and paused states, explicit focus policy and transition-frame input ownership.

- Add a playable-character tutorial combining typed input, Kenney sprite animation
  and camera following, with explicit focus/reset policy and native replay checks.

- Add a minimal playable dialogue starter and a guided learning path with explicit
  defaults; put the first conversation before advanced reference material.

- Refresh the dialogue showcase transcript with readable speaker-separated passages,
  a scroll indicator, clickable bracket controls and [ / ] keyboard scrolling.

- Add an F4 dialogue staging tour with opposite character portraits, speaker-specific
  bubbles, per-line position overrides, bilingual content and document-aware checkpoints.

- Expand Beacon Harbor rich-text presentation with an F3 bilingual tour, nested
  decorations, thought/whisper treatments, palette-aware colors and timed reveal.

- Add bundled Lorelei portrait variants and three additional reference-based dialogue
  frames to Beacon Harbor; retain the four original styles and portrait backgrounds.

- Expand Beacon Harbor with a branching bilingual story, remembered choices, four
  dialogue-focused UI styles, independent portrait placement, and scrollable history.
  Add native visual coverage across styles, portrait layouts and window sizes.

- Add Beacon Harbor, a runnable LÖVE dialogue showcase with interchangeable presenters,
  headless/native checks, localized rich text, optional audio, bounded channels and
  explicit accessibility controls; document small adoption paths and icon tradeoffs.

- Group dialogue runtime internals under `tuadialogue/` and independently runnable
  examples under `examples/dialogue/`; preserve the public runtime entry and replacements.

- Keep unsaved workspace Lua catalogs/imports synchronized for dialogue diagnostics
  and refactor conflicts; navigate forwarded character definitions to their source.
- Diagnose unreachable dialogue sections conservatively and support `@entry label`
  declarations for host-started sections, including flow navigation and rename.
- Show redacted dialogue runtime issue identities and transition-budget limits;
  qualify authoring/refactoring and dependency refresh in the native editor.

- Show bounded, redacted dialogue translation provenance in the Runtime Inspector,
  including rich-text locale/source fallback and explicit unknown provenance.

- Inspect dialogue action-handle status and ignored completion attempts, including
  late calls after cancellation, without retaining callbacks or exposing results.

- Add optional bounded dialogue sampled history to the Runtime Inspector,
  retaining recent lifecycle/issue changes without text, context or payloads.

- Add opt-in dialogue player sampling to the Runtime Inspector, showing state,
  waits, action IDs and issue codes while omitting text, context and payloads.

- Preserve open LSP buffers after disk deletion so incremental edits, diagnostics
  and dialogue previews remain synchronized through file recreation.

- Refresh dialogue previews after workspace file changes and deletion/recreation,
  preserving unsaved buffers and rejecting obsolete responses and source links.

- Add a bounded conversation map to dialogue previews, with loops, numbered
  source-linked routes, shared pan/zoom and keyboard navigation.

- Preview substituted dialogue lines, choices and reasons from explicit mock args
  and bindings, with authored-text disclosures, source-linked errors and output limits.

- Add explicit in-memory mock JSON to the dialogue preview, with bounded,
  independent condition probes, source-linked errors and an authored-view reset.

- Add an experimental source-linked dialogue outline with compiler-backed routes,
  unsaved refresh, invalid-source clearing and bounded rendering.

- Add project-scoped authored voice cue completion, hover and references, with
  JSON-safe edits and explicit separation from host audio resource resolution.

- Refresh direct `return require(...)` facade exports from current editor overlays
  instead of retaining stale types inferred from disk.

- Use parser attachment rules for dialogue expression authoring, with full-name
  completion edits and checks for invalid ownership and duplicate metadata.

- Refine dialogue context-path authoring with shared member replacement ranges,
  imported-type refresh coverage and isolation from branch targets and literals.

- Refine typed dialogue action/event completion with cursor-prefix matching,
  whole-token edits and isolation from nested keys and escaped payload strings.

- Add file-local dialogue flow references and rename across all target forms,
  validating unsaved scripts and conflicts while preserving prose and payloads.

- Add a dedicated dialogue document formatter to CLI project/explicit/stdin/check
  modes, editor document formatting and read-only previews, preserving prose and
  metadata without applying Lua layout.

- Add typed dialogue placeholder completion, hover and binding navigation, with
  incomplete-text recovery, imported-context refresh and Unicode-safe name edits.

- Connect explicit dialogue text-ID rename and references with locale entries and
  typed localization calls, preserving unrelated identities and rejecting conflicts.
  Nested projects no longer contribute dialogue IDs to their parent's catalog index.

- Add dialogue label/flow-target completion, hover and definition with incomplete
  target recovery, unsaved-edit freshness and full Unicode-aware replacement ranges.

- Add opt-in v3 settled-boundary checkpoints for action/event registry dialogues,
  preserving typed event timers and action graph compatibility without replaying
  handlers. Pending/executing actions and default registry exclusions stay intact.

- Preserve constructed dialogue player types through module re-exports, named fields
  and factories in shared editor analysis, including dependency-edit refreshes.

- Preserve literal Save enum unions through nested schemas, imports and editor
  queries; computed mutable lists keep conservative string types.

- Add an optional typed Save-backed dialogue checkpoint recipe with explicit host
  save/load calls, rebound facts, failure tests and native restart qualification.

- Add a typed durable-dialogue host recipe using Save intents and receipts, with
  crash-window tests and native process-restart qualification. Local gameplay and
  receipts share one save record; core action-checkpoint exclusions stay unchanged.

- Add version-2 typed-context dialogue checkpoints with owned, schema-validated
  locals, rebound gameplay facts, condition/binding graph compatibility and
  transactional rejection of unavailable saved choices. Plain v1 remains compatible;
  action/event registry persistence is still excluded.

- Add opt-in bounded dialogue history with original displayed text/locale, accepted
  replies, count/string-byte limits, owned snapshots and explicit redaction/clearing.
  History remains separate from execution checkpoints and releases on disposal.

- Add bounded, versioned checkpoints for plain dialogue line/choice/wait boundaries,
  with graph compatibility validation, transactional fresh-player restore, logical
  timers and delivered-event flags. Restored presentations remain silent. Action
  registry persistence remains follow-up work.

- Document and demonstrate a typed host conversation-skip policy that refuses
  non-cancellable pending actions, preserves settled results, and uses existing
  lifecycle cancellation for explicitly cancellable work.

- Add a playable typed dialogue audio adapter example with original chatter samples,
  recording cues, bounded source pools, private pitch variation, independent mute,
  pause/resume and lifecycle cleanup. Core dialogue stays audio-independent.

- Add schema-10 dialogue voice metadata and typed shared speech profiles, with
  per-line overrides/silence and explicit host-owned locale fallback and mixing.

- Add schema-9 authored dialogue waits and typed suspension/resume, freezing dialogue
  and reveal clocks while retaining queued host-action results. Older scripts keep
  their existing schema selection.

- Add typed `Dialogue.actionHandle` for host-managed asynchronous actions, with
  single settlement, explicit result consumption, pending status and lifecycle-safe
  cancellation. Existing synchronous handlers and authored scripts stay compatible.

- Connect schema-8 rich dialogue templates to owned localized presentation runs,
  literal placeholders, source ranges, and reveal pauses/rates. Typed document
  authoring and explicit `.tdialogue` `@text rich` scripts are supported, with
  mark completion/hover, catalog validation and rich translation extraction.

- Add typed `I18n.dialogueTemplate` to select unexpanded dialogue templates with
  actual locale/plural metadata, preserving the existing string resolver behavior.

- Add optional typed `Dialogue.reveal` with Unicode 15.1 grapheme-safe reveal,
  owned byte-range mappings, silent finish/reduced-motion behavior, and bounded
  speech-blip cues with lifecycle identity and authored rich timing.

- Shared dialogue characters support named expressions selected with `@expression`,
  with typed metadata, editor queries, per-line portrait resets and host-owned animation.
  Expression scripts emit schema 7; portrait-only scripts remain compatible.

- Add typed registered dialogue actions with explicit host dispatch, boolean outcome
  targets, stable source identity, lifecycle-safe faults, and shared editor diagnostics.

- Dialogue scripts can import typed notification contracts with `@events` and emit
  validated structured payloads with `@emit`. Typed readers, context composition
  and shared diagnostics/editor queries are available; these scripts use schema 5.

- Dialogue timed events can carry explicit document-scoped IDs and source locations.
  Scripts using `[id:...]` emit schema 4; legacy event records remain compatible.

- Dialogue scripts now pass shared character portraits to snapshots and support
  `@event shown|revealed` timing plus optional `@timing hold/fade` hints. The typed,
  renderer-independent player returns once-per-visit events with lifecycle tokens;
  the extension highlights the new directives. Hosts retain rendering and pause policy.


### Added

- Localize dialogue lines, choices and character names through existing catalogs,
  with independent player locales, scalar placeholders/plurals and no event replay
  when switching language. Preserve line IDs and optional logical document IDs in
  schema-1 assets; the runtime still accepts legacy structured input.
- Add read-only `tua dialogue-extract` manifests and dialogue source coverage,
  navigation, placeholder validation and drift warnings in Localization Explorer.
  See the runnable `examples/dialogue/localization` English/French host.

- Dialogue scripts can import shared typed character modules with `@characters`.
  The updated extension adds `.tdialogue` highlighting, character completion,
  hover and definition navigation, including unsaved edits. Check/build/watch
  validate character references without executing project code.

- Add typed `Dialogue` and `BoundedQueue` builtins with reference-driven runtime
  imports, lexical shadowing and existing explicit-import compatibility.

- Add the shared version-one `.tdialogue` parser and Lua-data emitter with stable
  text IDs, speaker declarations, labels, narration, choices, explicit endings
  and source-ranged `TL5012` validation. The frontend feeds the typed headless
  player. Project check/build/watch now compile typed dialogue imports, retain
  last-valid development output, track source maps and enforce project-wide text
  IDs. The current localization and editor additions are listed above.

## [0.11.0] - 2026-11-23

### Release summary

Tua 0.11.0 improves everyday editing and game workflows while strengthening
type checking and generated Lua. The formatter now uses readable shared defaults
in the CLI and editor, supports selected files and stdin, and has fixes for
stable wrapping across nested calls and control-flow headers. Builds can reuse
verified outputs across invocations, and compiler, runtime, and benchmark
provenance is easier to inspect. Game APIs gain typed bounded FIFO queues,
deep read-only borrowed views, deterministic named random streams, and more
capable shader preloading and reload hooks. ECS readers, behavior-tree actor
contracts, causal traces, and native LOVE scenario replay make larger gameplay
systems easier to inspect and validate. The extension also improves agent
setup, game run/debug context, asset suggestions, and run-terminal reuse.

#### Highlights

- Keep editor and CLI formatting consistent, format explicit source files or
  stdin buffers, and avoid unstable output across repeated passes.
- Model read-only collections, bounded queues, behavior-tree actors, imported
  exports, callback results, and nullable ECS wrappers with stronger shared
  type information.
- Preload and hot-reload shaders with progress, source-mapped diagnostics, and
  a callback for restoring uniforms and textures before activation.
- Build, run, debug, and inspect bounded live debug context from supported
  editor agents; configure terminal-agent MCP access from the extension.
- Cache successful unchanged builds and capture native LOVE scenarios with
  isolated saves, scripted input, assertions, and provenance.

#### Upgrade notes

No project configuration migration is required. The formatter's default output
is more readable and may reformat existing files; review the diff before
applying it to a project. Named `Rot` random streams are opt-in and have their
own stable derivation contract; adopting them changes generated results, while
existing `Rng.new(seed)` sequences remain unchanged. Shader preloading and
scenario capture are optional. Update the CLI/server and extension together.

### Fixed

- Nullable ECS lookup wrappers retain payload types across early guards, imported
  schemas and re-exports, including completion and argument/field diagnostics.
- Narrow nilable values in negative-condition `else` branches, and preserve
  `LuaAssert` guards in typed test callbacks.

### Added

- Add typed bounded FIFO queues and deep `Readonly<T>` borrowed views for
  collections and records, with shared type checking and editor support.
- Add deterministic named `Rot.Rng.stream(seed, name)` streams that stay
  independent of one another and do not modify LOVE's global random generator.
- Format explicit source paths and stdin buffers from `tua fmt`, using project
  settings while keeping stdin output isolated from status text.
- Expose compiler build provenance to the CLI and editor, and show bounded
  causal traces from opted-in store snapshots in the Runtime Inspector.

- Runnable pause/input routing example using existing input instances and tween
  groups, with native checks for held keys, mode gating and independent clocks.

- Opt-in native LÖVE scenario runner with scripted input, isolated test saves,
  PNG/video capture, outcome assertions and compiler/runtime provenance.

- `tua build` persistently reuses successful unchanged builds, validating compiler,
  configuration, input and output contents and replaying warnings. `--no-cache`
  forces the normal build path; changed inputs still receive a full build.

- Shared formatter defaults separate crowded statements and expand multiline
  runtime tables one field per line, preserving compact simple expressions and
  Lua call-disambiguating separators. CLI and editor formatting use the same layout.

- Behavior-tree actor contracts flow from annotated leaves and action hooks
  through combinators, definitions, runners, and module exports. Incompatible
  contexts are checked; the ECS example uses typed actor and runner schemas.

- Indexed compound-assignment targets capture their receiver and key once, with
  Lua 5.1-compatible lowering and the existing operand type checks.

- LÖVE performance captures and CPU-profile exports retain runtime/JIT state,
  target and build-manifest identity, measurement context, and optional benchmark
  provenance while keeping unavailable fields explicitly unknown.

- `ECS` worlds provide typed `reader(component)` functions for repeated indexed
  access, preserving nullable payload types and observing current storage after
  replacement, removal, destruction, and world clearing. Reader bindings appear
  in the ECS Explorer alongside queries.
- `ShaderScan:preload` processes one named shader per update, reports progress
  and errors, supports cancellation, and reuses the existing shader collection.
- `ShaderScan.on_compiled` runs after initial and reload compilation, before
  activation, so games can restore uniforms and textures. Failed setup keeps
  the last working shader.
- Give VS Code agents editor tools to build Tua projects, run and debug LÖVE
  games, and inspect bounded run output, stack frames, and locals from a paused
  Tua debug session. MCP project summaries now expose the running CLI path so
  terminal agents can invoke the bundled compiler through their terminal tool.
- Expose the bundled read-only MCP server to supported VS Code agents, and add
  an explicit setup command that provides client-specific MCP settings and a
  stable extension-managed CLI path for terminal agents.
- Register the selected terminal agent through its native CLI when available,
  then verify its saved Tua MCP entry. Keep manual settings as a fallback.

### Fixed

- Direct `require("module").field` and literal bracket accesses preserve exported
  types in project checking and editor queries. Local shadows of module imports
  keep their lexical contract and completions.
- Reassigned typed factory results retain nested literal unions. Callback return
  inference includes captured local types and forwards a final call's multiple
  results, while parenthesized calls retain Lua's single-result behavior.
- Save migration entries accept named and imported functions with the same
  argument and snapshot-result checks as inline callbacks.
- Validate declared historical save schemas against their direct migration
  callbacks before accepting a typed save contract.

- Formatting long inline branches and tables inside control-flow headers stays
  stable across repeated formatting passes.

- Close formatter function-header state when the last parameter and closing
  parenthesis share a line, keeping later wrapped calls stable after one pass.

- Count type aliases and type imports referenced by ECS component schemas as
  used, including transitive alias dependencies and module aliases.

- Keep shadowed ECS, Save, and I18n bindings out of the shared built-in catalog,
  preventing source-order-dependent checking and editor types.

- Distinguish comparisons in inline function bodies from generic headers, preventing
  later annotations from being erased and reported as unrelated parse errors.

- Preserve imported literal-union field contracts through assignment and nested
  inferred records/arrays, keeping checking and editor type information aligned.

- Cache reusable ECS query bindings while preserving live membership, smallest-store
  selection, and nested clear/rebuild behavior. ECS Explorer allocation hints now
  describe wide queries as allocating per invocation, not per matched entity.

- Rebuild and isolate each VS Code LÖVE debug session on Restart so an ending
  session cannot remove the next game's debugger bootstrap or source maps.
- Keep generated build assets and source-root-prefixed duplicates out of LOVE
  asset-path suggestions, and match partial paths inside existing strings.
- Preserve `ShaderScan` scanner method signatures and shader collection types
  when exported through a project module.
- Reuse an idle LÖVE Run task terminal for the same configuration instead of
  opening a new terminal on every run. Keep overlapping and changed runs separate.
- Navigate from a class `implements` clause to the local or imported protocol
  declaration.
- Navigate from a field read on a local `store:get()` result to its initial
  state key, including after an unsaved edit.

## [0.10.0] - 2026-11-17

### Release summary

Tua 0.10.0 adds optional game systems for localization, typed saves, and
logging. Catalog-backed localization checks translation keys, placeholders,
locales, and coverage while editing. Save contracts describe JSON-shaped
snapshots, support explicit migrations, and persist stores through revision
polling. The Log API can write scoped messages to the console, a buffered file,
or an optional on-screen overlay. These runtimes are included in a game build
only when used; existing Lua and LÖVE projects can keep their own solutions.

#### Highlights

- Complete translation keys and named arguments, inspect localized text in
  hover, navigate to catalog entries, and compare locale coverage in the
  Localization Explorer.
- Define typed save schemas with bounded writes, two-slot verification,
  recovery choices, and store bindings that avoid serializing on every edit.
- Profile a LÖVE game for a short development capture: inspect slow frames,
  sampled CPU stacks, selected game-system boundaries, and source-mapped
  failures. Export a `.cpuprofile` or open an approximate flame chart with the
  optional viewer.
- Start Tua runs and profiles from VS Code's Run and Debug view, with the same
  run configurations available from Tua's project tools.
- Find source-linked game logs and errors more quickly, and opt into buffered
  file logs or a bounded on-screen log overlay when a game needs them.
- Keep inferred store and save types useful across files and nil fallbacks,
  and type stable translation results more precisely. Large-workspace type
  sharing and cancellable reference scans also reduce editor memory and
  contention without suppressing diagnostics.

#### Upgrade notes

No project configuration migration is required. Localization stays disabled
until `[i18n]` is enabled; saves, logging, and profiling are used only when
requested. `ECS` and `Tween` are the preferred built-in names; the existing
`ecs` and `tween` spellings remain compatible. Update the CLI/server and
extension together. For save contracts, keep a stable LÖVE save identity and
provide a player-facing recovery choice before calling `acceptRecovery()` or
`reset()`.

### Added

- Export timed LÖVE CPU samples as `.cpuprofile` and open them directly in the
  optional Flame Chart Visualizer; keep the sample timeline bounded and label
  callback batching and source attribution as approximate.

- Add **Show Run Options in Run and Debug** and a shortcut from Tua's Run
  Configuration view so a collapsed Run and Debug section can be reopened;
  remove a size hint that VSCodium ignores for built-in view containers.
- List Tua's optional debugger, shader-highlighting, and file-icon companion
  extensions in setup, with install-on-click actions and a reminder that the
  flame hot-reload button is built in.
- Add an opt-in **Profile LOVE Game** development capture with bounded frame
  timings, LuaJIT CPU stacks, source-map links to Tua and generated Lua, a
  chosen frame budget, and manual or timed stop. Ordinary builds are untouched.
- Add selectable ECS, behavior, signal, audio, and asset boundary timing for
  short captures, with bounded recent-call context and source-mapped failure
  reports. Selected wrappers are restored after capture.
- Add optional bounded keyboard/mouse capture and same-project input replay in
  temporary development launchers, with a controlled seed and explicit
  nondeterministic-runtime limits.
- Show the shared Tua LOVE run configurations in VS Code's Run and Debug
  sidebar, with Profile/Stop Capture controls in both run views.
- Offer a Tua LOVE launch in VS Code's Select and Start Debugging picker when
  the workspace has `tua.toml`; custom `launch.json` files remain optional.

- Add opt-in `[i18n]` localization for LOVE projects, with source-relative Lua
  catalogs, a pinned Smiti18n runtime, and automatic `I18n` import only in
  files that use the built-in.
- Complete translation keys, named arguments, and locales; show catalog-backed
  hover, navigation, references, rename, diagnostics, safe missing-key stubs,
  and a searchable Localization Explorer in VS Code.
- Infer stable literal translation result types from catalog entries, and
  package only the runtime and catalogs needed by a using build.
- Expose a typed `store:revision()` counter for polling mutations without a
  whole-store subscription; increments remain allocation-free, including for
  no-op and partially failed updates.
- Add opt-in typed `Save` contracts with bounded JSON, direct migrations,
  verified two-slot writes, explicit recovery, and revision-polled store
  persistence. A using `.tua` file imports its runtime automatically.

- Add the optional `Log` game API with levels and filterable scopes. Its Lua
  runtime is bundled only when referenced from Tua source.
- Let games opt into buffered file logs in the LÖVE save directory, with
  explicit flush and close calls and immediate flush for error-level messages.
- Let games show a bounded log overlay with `Log.draw()`, without adding a
  frame hook or rebuilding text when the messages have not changed.
- Prefer `ECS` and `Tween` module globals for consistent game API naming while
  keeping `ecs` and `tween` as compatible spellings. Standard lint rules warn
  when used locals or parameters hide preferred built-in module names.

### Fixed

- Keep wide translation coverage tables inside the Localization Explorer's
  scrollable pane in narrow editor columns.
- Load the bundled localization runtime with LuaJIT's standard Lua 5.1 module
  search path, which does not always include `?/init.lua`.
- Apply a nested project's `[i18n]` configuration to its editor diagnostics,
  completion, hover, navigation, and Localization Explorer instead of treating
  `I18n` as undefined when the repository root is open.
- Allow the release helper to validate and tag a versioned candidate commit
  without making a second release commit.

- Skip unrelated source-map line scans when converting large LÖVE CPU captures,
  keeping the extension host responsive at report completion.

- Make the Command Palette CPU export save the latest LÖVE capture instead of
  requesting an unsupported server artifact; remove the unavailable heap
  summary command.

- Report errors raised while loading a profiled game's main module, preserving
  the original failure and its source-mapped traceback before sampling starts.

- Start exported LÖVE flame charts at the first retained callback after a long
  capture, and show how many earlier callbacks were evicted.

- Keep Package as a one-time action so the Play button defaults to Development
  even when an older workspace remembered Package as its selection.

- Infer plural translations as strings when catalog shapes agree, and use the
  required `other` form if a locale's plural rule selects a missing form.
- Widen inferred store state before constructing method signatures, so stores
  initialized with string literals retain usable `set` types across factories.
- Preserve the inferred snapshot type through `saved or defaults`, including
  Store member completion and checker errors after importing a save contract.
- Resolve assertion guards only for the name being queried, avoiding repeated
  analysis of unrelated save-result variables during `tua check` and editor requests.

- Share builtin type aliases in the project type database instead of copying
  their nested types into every module, reducing warm LSP memory use in large
  workspaces while preserving imported type lookup and editor assistance.
- Stop canceled CodeLens reference-count scans without caching a partial
  reference index or continuing through the remaining project files.
- Keep hover, typing assistance, and diagnostics responsive while CodeLens
  reference counts build on a separate worker after opening a file.
- Keep pull diagnostics complete after the typing debounce even when editor
  requests are queued, so a refresh cannot leave a type error hidden.
- Infer each return position through calls to methods of a locally declared
  non-generic class, including methods with unannotated parameters.
- Resolve imported instance types used in class fields for method completion,
  hover, and signature help, consistent with Go to Definition.
- Keep completion and formatting responsive when a large file is edited while
  fast diagnostics and inlay hints are being refreshed.
- Import the optional localization and save runtimes when their module values
  are forwarded, while leaving unrelated table properties out of the build.
- Reject dotted localization catalog path components at configuration time,
  before Lua `require` would fail at game startup.
- Report a damaged save peer as `damaged_slot_unverified` and keep writes
  blocked until recovery is accepted, without implying that progress rolled back.
- Avoid rescanning unrelated modules and repeated function declarations when
  resolving a side-effect imported global on hover or navigation.
- Preserve exported type-alias origins through Tua and Lua forwarding files,
  so declaration-file fields complete and navigate after unsaved edits.
- Avoid attributing a side-effect imported global to its original definition
  after this file or a required module may reassign it.
- Hide References and Implementations hover links for unknown dot/colon
  members while keeping those actions on known members and imported globals.
- Show the source signature and documentation on globals introduced by
  side-effect imports when one reachable definition is unambiguous.
- Keep Go to Definition, references, and rename on the correct lexical binding
  when a local is shadowed, including anonymous callback parameters.
- Skip preview inspection requests for unrelated hovers in files containing
  sprite, state-machine, or behavior-tree declarations while retaining preview
  links on declarations and same-file references.
- Preserve imported class instance members and navigation through forwarding
  functions when an upstream provider has a recoverable syntax error.
- Keep completion, hover, and signature help on healthy later lines when a
  local statement is malformed on cold open, without promoting text inside an
  incomplete function body or comment into top-level symbols.
- Show project-inferred types in hover for locals derived from module values
  through forwarding files, including Store and LOVE call results.
- Keep project-aware type checking active for recoverable syntax errors, so
  an imported class call does not report a false receiver mismatch while a
  nearby line is incomplete.
- Complete fields from declared signal payload records inside unannotated
  handlers, including nested records through module imports.
- Keep syntax errors after a class on their original Tua source lines, rather
  than reporting generated parser lines in CLI and editor diagnostics.
- Link LOVE runtime errors and scoped log messages to their Tua call sites in
  both Run and Debug output. Show source locations in Game Console rows, open
  the console after a failed normal run, and provide a direct Game Logs status
  action.
- Count imported instance types used in class fields as real type uses, so
  those fields no longer produce false unused-import warnings.
- Navigate between signal listeners and emitters across files when an event
  has no explicit declaration; include all handlers as navigation targets and
  show project-wide counts in event hover.
- Avoid jumping from an unresolved member call to an unrelated same-named
  method; preserve navigation for typed generic and imported class instances.
- Open VS Code's Debug Console when starting a Tua LOVE debug session. The
  debugger's output-event test now checks that game `print(...)` reaches it.

## [0.9.0] - 2026-11-14

### Release summary

Tua 0.9.0 focuses on the responsiveness and clarity of everyday game editing.
Ordinary hover and hidden previews avoid unnecessary analysis, while module
export inference does less work on large projects. The extension adds more
useful views for fonts, sprite timing, state-machine routes, ECS relationships,
and server health. Type checking and editor assistance also stay aligned more
often across imported classes, generic results, signals, and audio snapshots.

#### Highlights

- Keep hover and workspace views responsive by skipping preview work that the
  current editor action cannot display. Large-workspace module indexing also
  avoids resolving unused imports.
- Preview a font with your own text, inspect effective sprite-frame durations,
  select crowded state-machine routes by name, and follow ECS relationships
  without losing the source reference.
- Retain useful types for imported generic fields, class receivers, and
  SignalBus payloads; reject misspelled top-level audio snapshot fields.
- Diagnose shader paths that would fail after build relocation, preserve code
  after inline `super()` calls, and keep formatting after generic aliases stable.
- Generate game workflows that install the matching checked Linux release CLI
  archive instead of compiling Tua for each run.

#### Upgrade notes

Update the CLI/server and extension together, then run `tua check` and
`tua build` in your project. Existing configuration needs no migration.
Previously accepted extra top-level `AudioSnapshot` fields now produce a type
error, and source-root-prefixed shader paths that fail in the build are
diagnosed. Existing generated GitHub Actions workflows are unchanged; rerun
`tua actions init` only if you want the new installer template.

### Changed

- Model-facing language guidance and offline evaluation now recognize generic
  classes, protocols, and opt-in game helpers instead of discouraging supported
  generic syntax.
- Module export inference reuses its semantic model across expressions in one
  file. In a matched 1,000-module LSP replay, cold completion improved from
  3.02 s to 2.66 s; large-workspace cold requests still need more work.
- Module export indexing skips type resolution for imported locals that no
  expression uses. A matched 1,000-module replay reduced cold completion from
  2.75 s to 2.28 s with sampled peak memory effectively unchanged.
- Newly generated game workflows install the matching Linux release CLI archive
  with checksum, provenance, and version checks instead of recompiling Tua on
  every run. Existing generated workflows remain untouched.
- Font assets now open a glyph and size preview from the Assets view and asset
  hover action, with an explicit load failure state and a reminder to check
  final rendering in LÖVE.
- Sprite previews show effective per-frame timing beside each frame and keep
  the frame strip closer to playback controls in narrow editor panes.
- State-machine previews list all event routes in the inspector, so dense or
  overlapping graph lines remain selectable by name.
- Server Health leads with an interpretation of the current snapshot and sorts
  sampled request methods by p95 latency, while distinguishing server timing
  from visible editor delay.
- Font previews let developers try their own game text at several sizes and
  keep that sample through a refresh.
- Procedural-map previews identify an old map while a newly requested seed is
  still generating.
- ECS Explorer relationships can be followed between components, systems, and
  queries in place, with a separate action to open the source reference.

### Fixed

- Saving an unrelated file no longer invalidates the Project files, Modules,
  Signals, and ECS sidebar data; Tua, Lua, and project config saves still refresh it.
- Hidden behavior-tree, state-machine, and audio preview panels defer edit-triggered
  analysis and rendering until reopened; visible previews remain live.
- Hidden Assets views refresh unused-asset diagnostics without building or
  transferring the full asset listing; opening the view still loads the full
  inventory.
- State-machine previews retain cursor-targeted selection and all-machine
  fallback while resolving both cases through one inspection request.
- Contextual inlay hints skip server analysis when no selection, explicit
  inspection, or active Lua debug session could show a hint.
- Ordinary hovers no longer request sprite, state-machine, or behavior-tree
  inspection when the file has no preview declarations, avoiding a visible
  hover delay after navigating between large files.
- Object-pool lifecycle warnings now identify a typed ECS component receiving
  an acquired value and explain the required cleanup; the warning remains until
  ownership transfer is explicitly acknowledged.
- The top-level `AudioSnapshot` now rejects misspelled fields such as
  `musicState` with `TL1016`, while ordinary Lua records stay open.
- The audio system example now guards dictionary bus lookups before reading
  snapshot fields, matching the precise snapshot types.
- `ShaderScan:load_shader` now diagnoses a source-root-prefixed literal path
  that will fail after build relocation and suggests the runtime path.
- Cold completion after an unfinished `:` now retains the receiver's scope,
  including imported generic factory results inside a narrowed branch.
- Clarified the supported cross-file spelling for generic instance aliases
  and protocol-bounded factory functions.
- Documented per-acquisition `TL5007` suppression for object-pool values
  deliberately handed to an ECS cleanup owner.
- Hover on nested fields of an imported generic class result now reaches the
  same specialized type as completion, including after provider edits.
- Audio snapshots expose typed `music`, bus, and analysis fields in completion,
  hover, and checking; the subscription-only `musicState` is absent from
  snapshot member suggestions.
- Formatting a top-level generic type alias no longer indents the following
  statement as if the alias were still incomplete.
- Imported SignalBus event payloads now check against their declared schema
  through both local aliases and module fields; direct-field signature help
  shows the same typed payload.
- Imported class instance aliases retain subclass assignability when a
  protocol-bound generic function is present in the same file.
- Inferred instances from imported class constructors and typed factories now
  retain their method receiver identity during checking.
- ShaderScan's feature example and guide use paths that exist in the built
  LÖVE game; a missing source-root-prefixed path now suggests the matching
  build-relative file when it exists.
- Subclass constructors execute assignments after an inline `super()` call;
  constructor flattening no longer drops later statements on the same line.
- Opening the same font again reveals its existing preview tab instead of
  creating duplicate webviews.
- Reopening a font preview reloads the font resource, so edits and replacements
  show their current rendered or error state.

## [0.8.0] - 2026-11-13

### Release summary

Tua 0.8.0 expands the game packaging and editor workflows around the existing
typed Lua compiler. Projects can build a portable `.love` archive, a web site
with a supplied LÖVE web player, or a custom package through an explicitly
configured pipeline. The editor now guides platform selection and provides more
direct paths from live development state to the source and static views that
explain it. Generated Lua remains the release output; the Runtime Inspector
continues to run only during opted-in development sessions.

#### Highlights

- Package for the web with hosting headers, or define a bounded custom target
  that receives the built game archive and publishes output only on success.
- Generate a GitHub Actions workflow with `tua actions init` for checked `.love`
  artifacts, downloads, and draft releases from version tags.
- Inspect audio cues, music scenes, behavior execution, ECS components, signals,
  stores, input, state machines, and pool pressure while developing a game.
- Navigate previews more easily with pan and zoom, separated state-machine
  routes, source-linked transitions, and clearer sprite-frame bounds.
- Keep useful types through imported factory results, SignalBus fields, ECS
  component imports, and Tween chains; correct audio-cue runtime defaults.

#### Upgrade notes

Install matching 0.8.0 CLI/server and extension builds. Run `tua check` and
`tua build` in each project after upgrading. Web packaging needs a separately
supplied standalone player; custom package pipelines run only when selected.
Existing `tua.toml` files need no migration. A workflow previously generated
from an unreleased CLI is left unchanged by `tua actions init`; review its Tua
source tag and update it to `v0.8.0` after that tag is published. The new
inspector views remain opt-in and do not add code to production packages.

### Added

- `tua actions init` generates a GitHub Actions workflow for checked `.love`
  packages, downloadable run artifacts, and draft releases from version tags.
  The generated workflow pins the matching Tua CLI source tag.
- Web packages now include static-host `_headers`, a fallback Apache
  `.htaccess`, and local testing instructions for the headers required by love.js.
- Project-defined `[[package_pipelines]]` add explicit custom packaging targets
  to the CLI and VS Code picker. Tua passes the built archive to a command and
  publishes its output only after success; failed runs keep the previous package.
- VS Code packaging now selects the project before the target platform, explains
  portable, Windows, macOS, and web outputs, checks supplied LÖVE runtimes, and offers
  to reveal or copy the finished package path from a Run view action.
- `tua package --target web --web-player PATH` creates a static LÖVE 11.5 web
  site from the game archive and a separately supplied standalone player.
- An experimental seeded procedural-map preview runs a bounded `Rot` sample in
  a temporary Tua/LÖVE project and shows maze cells, route, and visibility
  without executing game code or adding preview helpers to release builds.
- The opt-in development Runtime Inspector now shows live audio bus gains,
  music state, voice counts, and up to 64 active cue records, linked to the
  static Audio Workbench.
- The opt-in development Runtime Inspector now samples behavior runner active
  paths and retains the latest 20 root results with step counts.
- Sampled ECS entity components now open all same-name static component
  declarations and their system and query relationships from the inspector.
- The opt-in development Runtime Inspector now shows Baton's active input
  device, bindings, control values, directional pairs, and pointer position.
- A selected development-inspector state machine can open its static diagram
  with a labeled, age-stamped overlay of its last sampled state.
- Recent events in the development Runtime Inspector now open their matching
  Signal Graph entry, or filter the graph when multiple buses share a name.
- The development Runtime Inspector can optionally retain the latest 20
  successful updates per store as bounded, reference-free state snapshots.

### Fixed

- Web package hosting templates now keep LF line endings on Windows checkouts,
  so generated hosting headers match other platforms.
- Formatting a table argument that closes mid-line no longer indents the
  following statements, including the bundled audio example on format-on-save.
- Opening generated Lua beside Tua now selects the line mapped from the
  source cursor after rebuilding, making vector lowering inspectable on demand.
- Sprite previews now mark every out-of-bounds frame in the timeline and show
  its exact source rectangle when selected, instead of waiting for playback.
- The opt-in development Runtime Inspector now shows each pool's peak active
  count and rejected release count without changing release builds.
- Tween fluent chains now keep their instance type after each setter, so later
  arguments are checked and setter completion remains available.
- LuaDoc function fields now retain all comma-separated return types, so
  Camera coordinate methods check and describe every returned number.
- Slow asset-inventory refreshes now show progress in the Assets view and clear
  that state when the latest request finishes.
- Source-mapped live signal, ECS, and pool entries now open their static
  project views from the Runtime Inspector.
- Asset hover actions now resolve the specific source reference instead of
  requesting the full project asset inventory on each hover.
- Type explanations now offer the editor's available quick fixes at the
  explained expression. Live state-machine entries link to their static
  source diagram, and asset-reference hover can reveal the indexed asset.
- The language server closes its LÖVE shader validator after each changed
  shader batch, while retaining cached results and avoiding repeated failed
  launches when the validator is unavailable.
- `os.date` now infers formatted strings and `*t`/`!*t` date tables separately,
  exposes the `OsDateTable` type, and types its arguments for checking and
  editor assistance.
- The Lua `os` catalog now types `os.time` input tables and common OS function
  arguments and results, including `setlocale` and `tmpname` completion.
- State-machine previews now separate arrows that converge on the same state
  and support canvas pan, pinch/Control-wheel zoom, keyboard zoom, and Fit.
- State-machine arrows can be hovered, selected, and opened at their source
  directly, with a larger pointer target than the visible stroke.
- Module graphs support the same pan and zoom controls and retain zoom after
  analysis refreshes.
- Signal graphs support canvas pan and zoom while keeping event, file, and edge
  selection available.
- Behavior-tree previews support pan and zoom without losing branch collapse
  or source navigation.
- Sprite grids now treat `frame.border` as spacing between cells, matching the
  editor preview and allowing atlases with no leading border to use their last
  row and column without clipping. The bundled astronaut example now selects
  all five color animations from the correct 128-pixel cells.
- Audio cues without a `looping` setting now pass a boolean to LÖVE's
  `Source:setLooping`, so ordinary static cues play instead of raising a
  runtime argument error. The checker now uses the same typed bundled-module
  import path as hover and completion.

- Modules returned through a local table now keep initializer fields in the
  project graph and imported-member completion, with source navigation to each
  field's declaration.
- Inferred functions that forward an imported class factory result now retain
  instance member completion across another module boundary, including after
  unsaved edits to the defining class.
- Workspace Modules now retries a filesystem-triggered refresh when the server
  has not yet advanced its analysis revision, so external Lua export changes
  and deleted modules appear without a manual refresh.
- Cross-module `is` checks now use class table identity, so unrelated classes
  cannot match when their generated numeric IDs happen to be the same.
- Generic class methods retain imported protocol bounds instead of reporting a
  false type mismatch after the constructor.
- Nested or imported SignalBus fields retain the payload types for `emit`
  calls, including calls with multiple event arguments.
- ECS calls through an imported world retain the imported component's field
  schema during type checking.
- Project hover shows an imported ECS component's field schema when `get` is
  called on a local world, instead of showing `any | nil`.
- ECS `get` and `remove` results preserve the possibility of `nil`, so unsafe
  field access is diagnosed and guarded access remains valid.
- Rebuilds refresh unchanged, compiler-owned bundled runtimes while preserving
  manually edited or project-provided runtime files.
- Module, Signal, ECS, and object-pool preview filters and modes survive
  analysis refreshes.
- Signal Graph event names remain visible when an event has long metadata.
- Signal Graph filters reset when switching workspaces, so a previous
  project's filter cannot hide the current project's events.
- Corrected the `make feature-examples-check` description: it validates guide
  mappings and descriptions; separate build checks compile the examples.

### Changed

- The Audio Explorer is now a cue and music-scene workbench with source-linked
  authored settings, asset status, isolated LÖVE audition, and transition
  checks. `tua/audioGraph` provides the shared compiler-backed detail.
- Added the opt-in `AudioDesign` global for bounded, seeded procedural
  SoundData cues. Referencing it emits its Lua import and bundles the helper;
  no source-level `require` is needed.

- Reworked the VS Code extension overview and added a focused editor reference.

### Tests and audit

- Custom package output tests now accept the host platform's path separators.
- Shader-validator timeout coverage now leaves enough process-start margin for
  parallel test load while still exercising a batch longer than one timeout.
- Shader runtime tests now create distinct temporary projects in parallel,
  avoiding intermittent missing output and cross-test source contamination.
- Added an installed-VSIX filesystem replay for Project files and Modules,
  covering create/change/delete events and unsaved dependency edits.
- The ordinary inspector soak command now measures post-collection Node heap,
  making its retained-memory assertion comparable to an explicit forced-GC run.
- Added emitted-Lua interaction tests for combined game features and installed
  editor checks for real Signal, ECS, and object-pool graph data and source links.
- Completed the feature and preview audit with reproductions, coverage limits,
  and independent review; the working notes are kept locally.

## [0.7.0] - 2026-11-11

### Release summary

Tua 0.7.0 adds erased generics and method-only protocols to the typed Lua
workflow. Generic aliases, functions, and classes retain useful types across
modules; explicit protocol conformance checks shared behavior without changing
Lua's runtime dispatch. The compiler still emits Lua 5.1-compatible source,
and the CLI, language server, and VS Code extension share version 0.7.0.

#### Highlights

- Define reusable generic aliases, functions, and classes, with constructor
  inference, bounds, and editor support for imported instances.
- Use protocols for unrelated classes that implement the same methods, with
  conformance diagnostics, navigation, and missing-method code actions.
- Add opt-in `BehaviorTree` and `Rot` game utilities, plus a source-linked
  static behavior-tree preview.
- Edit shaders with include-aware diagnostics, uniforms, and hot reload through
  `ShaderScan`, including recovery after a failed first compile.
- Find and fix problems faster with improved completion, hover, previews, and
  source navigation across the project.

#### Upgrade notes

Install matching 0.7.0 CLI/server and extension versions. Run `tua check` and
`tua build` in each project after upgrading. Stricter generic inference,
protocol conformance, and mutable-array checks can reveal previously accepted
typing mistakes; review those diagnostics and add precise annotations where
needed. The new game utilities remain opt-in and are emitted only when used.
No `tua.toml` migration is required for the changes in this release.

For very large projects, cold editor requests can still take several seconds.
In a synthetic 1,000-module stress test, repeated concurrent edits also pushed
the language server above 2 GiB of memory. Ordinary-sized projects and a
separate 17-file LOVE project passed the release performance checks; large
workspace latency and memory tuning remain open work.

### Fixed

- Missing shader includes now report project paths with source-style slashes
  on Windows, matching editor diagnostics across platforms.
- Constructors with repeated writes to a field now preserve initialization
  order on LuaJIT instead of emitting duplicate table keys.
- Behavior-tree runners reuse completed node-state tables, reducing allocation
  during steady reactive updates while preserving per-actor progress.
- Go to Definition in large projects no longer repeatedly scans every require
  binding while assembling imported module information.
- Preview refreshes now keep the newest result in module, signal, ECS,
  object-pool, audio, and server-health views when requests finish out of order.
- Audio Explorer now has themed loading and retry states, source actions using
  the shared location handler, keyboard focus styling, and a webview CSP.
- The signal graph's controls and empty-state guidance fit within narrow editor
  panes.
- Module, signal, ECS, object-pool, and server-health views use the editor's
  focus color for keyboard focus indicators.
- Sprite, state-machine, and behavior-tree previews show workspace-relative
  source labels where available while retaining full source locations.
- Imported generic class methods used as final arguments of another call no
  longer produce a false missing-argument diagnostic; unresolved multi-return
  tails retain their possible arity until project analysis.
- Colon completion now omits non-callable fields while retaining callable
  members and leaving dot-field completion available.
- `Rot.Dice.roll` now rejects a numeric bonus too large to remain finite.
- Zero-radius `Rot.Lighting` now respects the light's alpha channel.
- `ShaderScan` now retries a shader whose first load failed when its source or
  an included file changes, allowing hot reload to recover after a correction.

### Added

- Add an opt-in static behavior-tree preview with source-linked nested nodes,
  top-level `setRoot` support, computed-branch markers, hover links, a branching
  tree layout with ordered, collapsible branches, and edit refresh.
- Add the opt-in `BehaviorTree.new()` Lua runtime with actor-specific runners,
  memory sequence/selector nodes, actions, conditions, waits, inversion,
  repetition, reactive and parallel composites, cancellation, and bounded updates.
- Add the opt-in `Rot` runtime module for seeded random streams, dice, colors,
  maze generation, grid paths, visibility, simplex noise, grammar expansion,
  and radial lighting. Its runtime is emitted only when a project references it.
- Add the built-in `ShaderScan.safe_send(shader, name, ...)` helper for optional
  shader uniforms. It skips uniforms removed or unavailable on the current
  renderer, emits one warning per shader/name pair, and reports whether it sent.
- Add the opt-in `ShaderScan` module's `load_shader(name, path)` support for
  project-root-relative GLSL includes, include cycles, and compiler diagnostics
  mapped back to their original shader file and line.
- Add `ShaderScan:update(dt)` polling for shader and include changes. It swaps in
  successful compilations, preserves the last good shader after errors, and
  avoids repeatedly printing the same failed edit.
- Expand shader includes in Tua's shared asset index so included uniforms are
  checked and available to completion, hover, definition, and shader validation.
  Edits to included files and open shader overlays refresh dependent shaders.
- Method-only protocols with explicit class conformance, protocol-typed
  parameters and arrays, explicitly typed protocol requirements with ranged
  diagnostics for omitted or empty parameter types, exported protocol types,
  and erased type-only imports.
- Generic type aliases with explicit type applications, exact arity diagnostics,
  structured substitution, typed lazy member lookup when full expansion is
  bounded, and named/namespace import and re-export support. Member queries keep
  concrete field types when wide aliases exceed the full-expansion budget.
- Generic free functions with symbolic body checking, independent call-site
  inference, imported/re-exported schemes, and `TL1015` diagnostics for
  conflicting or unsupported inference.
- Cache identical generic call specializations during one source-file check and
  bound distinct instantiations to 4,096; report the limit once with `TL1015`
  instead of allowing generated call-heavy files to consume unbounded checker
  work.
- Generic classes with constructor inference, substituted field and method
  members, nominal invariant arguments, editor completion/navigation, applied
  generic-parent substitution, generic `super(...)` initializer checking,
  exact `TL1004` arity diagnostics, and erased Lua output. Exported generic
  instance aliases preserve class identity and member types across named,
  namespace, and re-exported type imports alongside the runtime constructor.
- Protocol bounds on generic function and class parameters, including imported
  and re-exported protocol identity, protocol-member completion in bounded
  generic bodies, and explicit-conformance checks during inference and type
  application.
- Generic function values specialize from known callback parameter and return
  signatures; callback-only inference for a generic callee stays ambiguous.
- Unbounded LuaDoc `---@generic T` function binders across parameter, vararg,
  and return annotations.
- Formatter preserves compact generic function headers, including bounded
  parameters, as valid Tua syntax.
- Generic binder comments survive type erasure in emitted Lua.
- Namespace type imports can qualify protocols in `implements` clauses.
- Semantic tokens identify protocol declarations and type uses with the LSP
  interface token class.
- Imported protocol member types remain visible in inlay hints and type
  explanations.
- Code actions can generate clearly unfinished, type-checked stubs for missing
  protocol methods, including imported requirements and subclass methods that
  already satisfy inherited requirements.

### Fixed

- Preserve concrete generic parent arguments when a non-generic subclass
  extends a generic class, including constructor checking, inherited members,
  `super(...)`, hover/completion, and invariant base assignments.
- Treat Lua comments as trivia between `export protocol`, its name, and its
  opening brace, including during editor recovery of an unfinished declaration.
- Correct the language guide's stale claim that native generic parameters are
  unsupported; it now points to the supported alias, function, and class forms.
- Identify inherited protocol requirements, including imported contracts
  implemented by a local base class, and link their declarations when a
  subclass override has an incompatible signature.
- Keep `protocol` and `implements` available as ordinary Lua identifiers,
  including in files that also contain Tua type syntax. Protocol declarations
  are now recognized only in declaration position.
- Explain required-argument, missing-vararg, and return-arity failures in
  protocol conformance diagnostics, alongside existing parameter and return
  type details.
- Preserve nominal protocol identity through mutually recursive cross-file
  method signatures, while continuing to reject incompatible implementations.
- Diagnose nested class/protocol declaration text in invalid protocol/class
  bodies instead of producing overlapping lowering edits or panicking.
- Keep protocol and generic class declarations inside Lua function, conditional,
  loop, `do`, or `repeat` blocks in the parser input so invalid nested
  declarations are diagnosed instead of silently erased as top-level types.
- Resolve Go to Definition for fields and methods on imported generic class
  instances, preserving the originating class declaration across modules.
- Stop generic alias expansion at the first repeated declaration, even when its
  arguments change, so recursive aliases retain a symbolic edge and diagnostics
  avoid expanding into long nested record chains.
- Show imported generic alias declarations with their binders and body instead
  of presenting them as a recursive zero-argument application.
- Compare generic override signatures after substituting the concrete parent
  arguments, including through multi-level generic inheritance.
- Ignore trailing Lua comments when reading protocol method return types, while
  preserving comment text during formatting and recognizing `--` inside quoted
  type literals.
- Report an unclosed protocol declaration with a targeted syntax diagnostic.
- Generic function inference keeps binders invariant when they occur inside
  mutable arrays, dictionaries, or record fields, preventing widened values
  from being written into narrower caller-owned containers. `TL1015` highlights
  the conflicting actual argument, callback argument, or whole call according
  to the inference failure.
- Resolve protocol imports referenced only by a class `implements` clause, so
  project diagnostics validate cross-file missing and incompatible methods and
  refresh those checks when saved or unsaved protocol requirements change.
- Reindex project state and republish diagnostics for open documents when
  workspace folders change, keeping push-diagnostics clients current after
  project roots are added or removed.
- Resolve namespace protocol re-exports to the original declaration identity
  during explicit conformance checks.
- Hide the synthetic receiver parameter from hover on colon-called protocol
  methods, matching signature help.
- Connect protocol method references and rename across requirements,
  implementations, and protocol-typed calls.
- Show protocol requirement comments in hover documentation, including when
  the contract is imported from another file.
- Preserve imported protocol members for completion while an edited consumer
  file temporarily has syntax errors.
- Adopt valid worker snapshots as coordinator last-good facts before edits, so
  invoked completion keeps imported protocol members after syntax errors.
- Classify colon-called members before type annotations in semantic tokens, so
  protocol method calls keep their method token class.
- Recover incomplete protocol bodies for current-buffer editor queries while
  retaining the unclosed-protocol diagnostic; build/check still reject the
  original source until its closing brace is present.
- Link protocol conformance diagnostics to their requirement declarations with
  LSP related information, including cross-file contracts.
- Do not report a protocol type import as unused when a class uses it in an
  `implements` clause.
- Identify the incompatible parameter or return slot in protocol method
  conformance diagnostics.
- Reject widening a mutable concrete class array to a protocol array, while
  keeping contextually typed protocol-array literals and existing class-to-base
  array compatibility.

## [0.6.1] - 2026-11-08

### Release summary

Tua 0.6.1 makes type errors easier to locate and understand, and fixes false nil
errors caused by incomplete multi-return inference. The CLI, language server,
and VS Code extension share this version.

#### Highlights

- Identify assignment destinations, function return slots, and invalid parameter
  defaults with more precise editor highlights.
- See missing required parameter names, excess argument counts, and explanations
  for functions that can finish without returning a required value.
- Preserve known return types and positions when another expression cannot be
  inferred, avoiding false nil assignment errors.
- Make the editor setup test wait for configuration updates while still detecting
  failed restores and preserving manual settings changes.
- Keep generated unit tests pending until dependencies are arranged, without
  eagerly loading LOVE modules.

#### Upgrade notes

No syntax or configuration migration is required. Diagnostic codes remain
unchanged. Update any custom CLI/server alongside the extension to use matching
types and diagnostic messages.

### Fixed

- Generated pending unit tests leave the subject import commented until runtime
  dependencies are arranged, preventing LOVE module-load failures before the
  placeholder test can be reported as pending.
- Function contract diagnostics identify return slots and named functions,
  explain missing return paths, name invalid parameter defaults, and list
  missing required parameters or excess arguments with navigable call ranges.
- Stabilize extension setup verification by waiting for configuration snapshots
  after preset changes, while continuing to reject failed restores.
- Assignment type errors identify the destination and call return position,
  with separate highlights for failing multi-return destinations and explicit
  context for missing assignment values.
- Preserve known types and return positions when another expression in an
  explicit multi-value return list cannot be inferred, avoiding false nil
  assignment errors.

## [0.6.0] - 2026-11-07

### Release summary

Tua 0.6.0 improves everyday editing, cross-file types, Lua output, and testing for
Lua and LOVE projects. It also includes the feature-audit fixes across game
runtimes, build ownership, formatting, and editor assistance. The CLI, language
server, and VS Code extension share this version.

#### Highlights

- Run typed and Lua specs with Busted, including native editor gutter buttons,
  dedicated test roots, mapped results, cancellation, and optional LuaCov coverage.
- Get consistent assistance for imported classes, chained expressions, callbacks,
  event payloads, declaration overlays, and literal overloads.
- Preserve Unicode edits, lexical symbol identity, module isolation, typed-header
  comments, and constructor identity through Lua emission and hot reload.
- Protect handwritten build outputs and preserve literal whitespace and adjacent
  statements during formatting and safe quick fixes.
- Repair reentrant game helpers, animation durations, audio timing, camera bounds,
  and vector arithmetic; refresh workspace sidebars as project files change.
- Browse LOVE and annotation documentation offline, with extension dependency
  security updates and expanded language, migration, and testing guides.

#### Upgrade notes

Update the extension and any custom CLI/server together. Busted must be installed
in the selected Lua environment; coverage also requires LuaCov. Production builds
exclude dedicated test roots and `_spec` files by default; use
`test.exclude_specs = false` for intentional production spec filenames.

Optional record reads and potentially absent ECS components retain `nil`.
Initialize required state and guard delayed resources or missing components.
Stricter default, callback, and call checking can reveal previously missed errors.
`TL4077` warns about field defaults after direct assignments in `init`; class
initialization order is unchanged. Explicit import organization/removal may change
initialization effects or order and remains excluded from safe fix-all. Review
project diagnostics before applying automated edits.

### Added

- Contextual types for ECS system and LOVE callbacks, literal-aware overload
  selection in signature help, and precise LuaDoc callable-field overloads.
- Workspace sidebar refresh for edits and file/document lifecycle changes,
  including Lua sources in Project files.
- Native editor gutter run buttons for discovered Busted suites and cases, with
  automatic read-only discovery when opening Tua/Lua files in trusted projects.
- Test sources receive built-in Busted and LuaAssert types for checking and
  editor support, including signatures, hover, completion, and common helpers.
- VS Code can scaffold a pending Busted unit test for the function under the
  cursor, in the configured test source tree, without replacing an existing spec.
- `math.round` and `love.math.round` accept an optional decimal-place precision;
  the default remains integer rounding, with half values rounded away from zero.

### Fixed

- Keep state-machine backward transitions and their labels within the graph
  layout when the editor stretches the preview canvas.

- Restore typing completion in projects with nested imports by reusing module
  analysis with validated dependency contents and resolution paths, preventing
  repeated import expansion from blocking other open files.
- Protect handwritten files during build cleanup and asset-pipeline output-root
  changes; verify cached generated bytes before restoring them.
- Preserve multiline literal whitespace during formatting and neighboring
  statements during unused-local quick fixes and safe fix-all.
- Preserve constructor self identity, reject invalid dictionary writes and
  missing reassignment values, validate parameter defaults, and retain optional
  nil assignments and shortened callback compatibility.
- Preserve types and provenance through inline imports, exported ECS components,
  declaration overlays, Lua overloads, and directly returned event buses.
- Repair reentrant stores, one-shot event listeners, state-machine transitions,
  pool ownership and tween cancellation; prevent nonpositive animation durations
  from hanging playback.
- Correct animation loop counts, audio voice limits and rhythm/loop timing,
  camera transforms and visible bounds, and extreme-magnitude vector arithmetic.
- Keep domain completion contracts consistent with signatures, preserve shader
  hover Markdown, and defer uncertain macro-generated shader declarations.
- Preserve backend test startup errors, source-map paths containing spaces,
  project refresh revisions and unsaved diagnostics; follow changed hot-reload
  output roots and newly created entry files.
- Remove unintended LOVE document-handler claims from fused macOS applications.
- Update VSCE, Azure Identity, `qs`, and `follow-redirects` to address npm
  advisories. Use patched `minimatch` for packaging and a tested, unaffected
  compatibility version for language-client file filters.

- Editor positions and edits use UTF-16 consistently across normal language
  features, graph/inspector navigation and model-completion round trips, including
  non-BMP text, cross-file rename, semantic tokens and formatting.
- Multi-root module resolution and declaration-library overlays retain project
  ownership, including missing dependencies and explicitly shared libraries.
- Named functions and inferred wrapper returns follow lexical declaration
  identity instead of conflating same-name functions in different scopes.
- Contextual callback return contracts, native typed varargs, call-result field
  assignments and Lua final-call argument expansion are checked consistently;
  definitely absent assignment slots retain their `nil` type.
- Native constructor inference works across compact, spaced, multiline and
  direct-chain expressions while respecting shadowed constructors. Expression
  hover maps native class coordinates back to original source.
- Invoked completion retains project autoimports; completion respects snippet
  capabilities, replaces right-hand suffixes, escapes asset filenames and avoids
  invalid dot-key insertions or duplicate LOVE method argument lists.
- Chained method hover retains signatures/documentation across legal whitespace;
  optional/default parameters are visibly distinct from required nullable ones.
- Typed function header comments survive Lua emission without panics, and
  hot-reloaded class constructors preserve identity through private helper closures.
- Formatting inline `else`/`elseif` branches that close their conditional preserves
  the indentation of subsequent statements, including nested inline blocks.
- Test Explorer cancellation escalates for unresponsive children. CLI and editor
  test logs are bounded without replacing backend status or structured results;
  discovery still rejects oversized JSON output.

### Changed

- Test Explorer offers a LuaCov coverage profile with mapped source-line
  decorations and per-file totals, combining coverage from selected test runs.

- `tua test --coverage PATH` exports source-mapped LuaCov line coverage, including
  unloaded project modules and explicit incomplete-run state. Coverage requires
  LuaCov in the Busted interpreter and excludes generated runtime helpers.

- VS Code Test Explorer discovers Tua/Busted projects and literal cases lazily,
  runs selected tests with mapped results, and supports cancellation and opt-in
  continuous testing after saved changes. Discovery never executes spec code.

- `tua test --list` discovers literal Busted cases without executing source.
  `--report PATH` exports versioned JSON results with mapped source locations,
  captured logs and explicit incomplete-run state for editor/CI integrations.

- `[test] source` provides a dedicated test root shared by analysis and Busted
  builds. Production builds/packages exclude that directory and, by default,
  `_spec` sources; `test.exclude_specs = false` preserves intentional production
  spec filenames. Check and format include dedicated tests.

- Semantic queries borrow the immutable alias catalog instead of copying it
  repeatedly, recovering completion/format latency after the inference fixes.

- All 18 recognized LuaDoc tags share one parser/completion/hover catalog.
  Explanations distinguish checked contracts from metadata-only tags, with
  a bundled **Tua: Open Annotation Guide (Offline)** command.

- Unclosed native class/method bodies retain editor semantics through bounded
  brace recovery, while strict parsing reports an actionable unclosed-class
  error. Strings, comments and valid nested Lua blocks retain their meaning.

- Nested callback defaults retain lexical reads of outer locals. Unused-local
  diagnostics, definition navigation and rename share those parsed references;
  inner parameter shadows do not count as reads of outer names.

- `TL4077` warns when a class field default follows a direct source-written
  assignment in `init`, making existing initialization order visible without
  changing runtime behavior. The warning respects lexical receiver identity.

- Timer migration includes a copyable HUMP instance declaration subset and a
  typed service adapter with cancellation closures, plus guidance for tagged
  timers, update ownership and dynamic engine services.

- `love.conf` distinguishes its initial window table from its nullable write
  contract. Reads and completion retain the initial state through option writes,
  and lose it after replacement, alias mutation, calls or capture.

- Asset metadata, path completion, diagnostics and shader inspection respect
  lexical loader bindings. Custom loaders no longer create false asset usage or
  rename targets; unfinished strings retain builtin path suggestions.

- Generated LOVE image decoder signatures accept `File` and `Data` (including
  `FileData`); `love.filesystem.newFileData` accepts a `File` source. Shared
  generator overrides keep checking and signature help aligned.

- `table.sort` comparator parameters inherit array element types in checking
  and editor queries. Typed callback arguments now check their bodies against
  contextual parameter/return contracts; nested parameter shadows stay local.

- Plain nullable record paths share guard refinement across checking and editor
  inference, with conservative invalidation for calls, alias writes and captures.

- Builtin `assert` narrows local values across checking, completion, hover and
  return inference. Shadowed/replaced assertions and calls inside arguments
  remain conservative; reassignment ends the guard.

- Anonymous callbacks accept optional and defaulted parameters with shared
  checker/editor contracts. Default lowering follows parsed function bodies,
  including single-line bodies and nested defaults with lexical helper shadows.

- Definition, references and rename follow native class call-result receivers;
  chained LOVE methods navigate to their documented builtin definitions. Void
  calls still terminate receiver inference.

- Definition navigation follows unique global functions introduced by static
  runtime imports, with cycle and ambiguity guards. Definition caches include
  the snapshot revision so unsaved dependency changes cannot reuse stale targets.

- Native class parameter definition, references and rename preserve original
  source spans through lowering, including multiline/defaulted headers and
  nested shadowing. Generated helper declarations remain hidden.

- Falling through an `or` guard retains the non-nil local type after member
  writes, restoring captured callback completion. Reassigning the local still
  invalidates that guard; discriminant-based narrowing stays conservative.

- Native method parameter queries reuse resolved class contracts for `Self`;
  editor narrowing maps original positions into parser coordinates, restoring
  guarded parent access inside class methods.

- Cross-file event payload inference uses imported method return contracts,
  including locals initialized from calls and unsaved producer changes. A single
  bounded refinement pass preserves conservative handling of dynamic calls.

- Imported native instance aliases retain recursive `Self` identity through
  arrays and fluent returns, preserving completion and hover without unbounded
  type expansion. Recursive LuaCATS safeguards remain in place.

- Completion, hover and signature help follow typed factory and indexed call
  receivers, including incomplete LOVE constructor chains. Void calls do not
  invent a receiver, and unsaved imported return types stay current.

- Full file checking and linting are deferred until diagnostic queries, reducing
  cold and post-edit completion work while retaining cached diagnostic results.

- Added `tua test` and **Tua: Run Unit Tests** using an installed Busted backend.
  Typed/Lua specs run from isolated build output with source-mapped failures,
  name/tag filtering, and explicit backend/interpreter selection.

- Reorganized the documentation around setup and everyday tasks, with focused
  Lua-basics, module/type-import, class, troubleshooting, and upgrade guidance.
  Added format-on-save setup and simpler audio onboarding examples.

- Added a Lua migration guide for singleton state, explicit services, native
  classes and typed adapters, including initialization and legacy loader pitfalls.

- ECS analysis skips unrelated method receivers and infers component arguments
  only for proven ECS operations, avoiding recursive work in ordinary Lua games.

- Semantic indexing reuses its resolver and skips impossible builtin-member
  lookups before attempting expensive receiver inference. Module literals are
  scanned once per index instead of once per identifier.

- Added a runnable cross-module polymorphism example covering base-typed
  collections, virtual dispatch, and typed adapters for unrelated objects.

- The **Export instance type** class action creates or exports an alias for use
  with type auto-import completion in consuming modules.

- Added a comments and documentation guide covering LuaDoc tags, native types,
  documentation completion, and current annotation limitations.

- Added `LoveColor` for shared numeric LOVE color arrays.
- Class method hovers include parameter/return documentation tags, including
  methods reached through imported class instances.
- Editor snapshots defer Lua emission validation until diagnostics are requested,
  reducing cold and post-edit completion work.

- Indigo Carbon tabs now use a distinct tab bar color for inactive tabs, while the active tab matches the editor background.
- VS Code bundles the LÖVE 11.5 API reference for offline use; LOVE definition
  stubs include the catalog descriptions and direct wiki links.

### Fixed

- Indexed record receivers now offer members during incomplete edits and retain
  fresh imported element types after unsaved changes in another module.

- Alias-identity checks reuse the shared built-in catalog instead of rebuilding
  every domain type for each lookup during module and class inference.

- Incomplete-file checking reuses the recovered type environment, preserving
  environment and body diagnostics without rebuilding the same semantic facts.

- Background workspace warming can adopt reused snapshot facts without
  rebuilding files or reporting them as failed warm jobs.

- Opening or closing an unchanged indexed file preserves cached analysis, while
  overlays still protect unsaved contents and reveal disk changes on close.

- Saving queues project diagnostics on the background worker instead of blocking
  the coordinator; newer edits still discard stale diagnostic results.

- Interactive requests reuse file facts published by other analysis workers.
  Edits retain unaffected snapshot facts before dependency invalidation, avoiding
  repeated file analysis during completion and hover.

- Locals with unresolved initializers still shadow outer or unrelated annotation
  contracts. Reassignments respect the nearest binding, including LuaDoc locals.

- `table.insert` checks append and indexed values against typed array elements,
  including index/count validation, while respecting custom library replacements
  and explicit dynamic values.

- Signature help selects zero-argument overloads for empty call slots, including
  `Text:getWidth(`, while retaining indexed overloads once an argument is typed.

- Project-assigned `Camera` and `tween` globals prevent built-in module
  injection across files. Editor metadata follows the same ownership, including
  unsaved assignment changes; explicit local imports retain their types.

- Nested module functions retain their signatures through table re-exports and
  callable `setmetatable` exports, including completion and argument checking.

- Local native/LuaDoc contracts follow declaration identities across scopes,
  checking, hover and return inference; same-named locals no longer borrow
  unrelated annotations. File-local completion remains available in trailing edits.

- Asset and runtime helper calls respect local bindings and parameters instead
  of rewriting engine wrappers or declarations with the same names. Nested
  default expressions and callback-local shadows use the same lexical lowering;
  helper comments and following source-map locations are preserved.

- LOVE configuration accepts `t.window = nil` to defer window creation while
  retaining window field checks and completion.

- Class methods and constructors retain default-argument contracts and emitted
  default guards; named functions following a class also read their original defaults.

- Exported plain-Lua functions retain untyped named parameters and `...`;
  wrappers such as SUIT callbacks no longer appear to accept zero arguments.

- Go to Definition follows named and renamed type imports and namespaced type
  uses through re-exports to the original type declaration.

- `table.remove` preserves typed array elements as optional results across
  checking, inferred function returns, and editor queries. Empty arrays require
  a nil guard; previously accepted incompatible assignments can now be diagnosed.

- Class-method parameter and loop receivers retain their types for member
  completion, hover, and signatures across normalized source coordinates.

- Invalid Lua-style class methods now explain the required brace syntax at the
  offending member, while nested Lua functions keep their usual `end` syntax.

- Event payload fields and inferred loop bindings now hover with their semantic
  types; member completion retains callback scope when its only statement is incomplete.

- LuaCATS output preserves native multiple returns in both function documentation
  and exported callable signatures instead of emitting one tuple value.

- Function documentation completion generates valid LuaDoc multiple-return lists;
  LuaDoc return annotations retain every comma-separated return type.

- Chained-call local and return inference uses the final method result, including
  multiple LOVE return values and imported factory results.

- Completion preserves cross-file event payloads during incomplete member edits,
  including member access inside calls, using shared recovered project facts.
- Locals initialized in the first statement of a guarded branch retain narrowed
  receiver types, including multiple values returned by imported class methods.

- Hovers inside class methods recognize parameter types and shadowed builtin names
  using original source positions.

- Class member definitions resolve through inferred array elements and loop
  variables, including arrays exported by other modules.
- Event handler payload inference follows imported and local bus aliases,
  preserves shadowing, and no longer recurses indefinitely when handlers forward events.
- Class source positions handle inline and unindented methods accurately;
  local hovers retain variable names, and valid formatted calls avoid false TL4037 warnings.
- Reloaded constructors retain nested exported class identity across successive
  reloads, so both existing and newly created instances receive later method updates.
- Imported event-parameter hovers use project inference instead of stopping at
  a file-local `any` result.

- Diagnostics and generated-Lua source maps now point into original class
  method bodies instead of the class declaration header.
- LSP folding ranges now include multiline `if` and `do` blocks.
- VS Code Marketplace and Open VSX listings show the extension README
  screenshots and repository links. Packaging now resolves them against the
  release tag's `editors/vscode` directory instead of the repository root.

## [0.5.1] - 2026-10-25

### Release summary

Tua 0.5.1 fixes a hung LÖVE process on macOS after the language server starts
or restarts. In trusted workspaces that reference shaders, the server keeps a
small LÖVE shader validator running between validations. That validator
waited for requests in a way that stopped it from processing window events,
so macOS showed it as not responding and wrote hang reports. It now waits for
requests on a background thread and keeps processing events, using almost no
CPU while idle.

#### Highlights

- Restarting the Tua language server no longer leaves a "Not Responding" LÖVE
  app on macOS.
- The idle shader validator stays responsive between edits; validation results
  are unchanged.
- Real-LÖVE regression coverage now validates again after an idle gap on the
  same validator process.
- Audio asset pipelines regenerate cached output after the 0.5.0 catalog
  formatting change instead of failing with `TL2011`.

#### Upgrade notes

No source or configuration changes are needed when upgrading from 0.5.0.
Reinstall the VS Code extension to pick up the bundled 0.5.1 server.

### Fixed

- The shader validator that the language server keeps running between
  validations no longer shows as a hung LÖVE app on macOS after the server
  starts or restarts. It now waits for requests on a thread and keeps
  processing window events.
- Audio analysis caches created before 0.5.0 are no longer reused. Their stale
  `catalog.tua` could be restored over the current file or rejected with
  `TL2011` (generated output would overwrite an unowned source file).

## [0.5.0] - 2026-10-25

### Release summary

Tua 0.5.0 expands the LÖVE development workflow with shader intelligence,
multiplayer run sessions, and an optional live Runtime Inspector. It also fixes
editor request failures, false nil-type errors, and formatter inconsistencies.

#### Highlights

- Shader assets and literal inline shaders gain uniform completion, hover,
  definitions, value checks, and compiler diagnostics. Validation prefers LÖVE
  with glslang as fallback; hot reload keeps the last working shader on errors.
- The opt-in Runtime Inspector shows ECS, state machines, signals, pools, and
  stores, with source navigation, configurable collection, and reconnect recovery.
- Named run configurations launch multiple local players, share builds and
  hot-reload watching, and provide per-player consoles and debug sessions.
- A unified project sidebar and optional setup walkthrough bring assets,
  previews, run tools, shader setup, and the Indigo Carbon theme together.
- Language-server requests stay cancellable and prioritize interactive work;
  correlated return values and compound guards narrow more accurately.

#### Upgrade notes

Run `tua fmt` once: table padding, unary operators, comments, and continuation
indentation now follow consistent formatting. The toolbar defaults to compact
mode; set `tua.editor.toolbarMode = "full"` to restore individual buttons.

Shader compilation is enabled for `tua check` and trusted editor workspaces
when a validator is available. Use `[shaders] validate = "off"` to disable
external compilation; the unsent-uniform lint remains opt-in. New `TL4076`
callback-order warnings can be disabled with
`[diagnostics] love_callback_order = false`. Runtime inspection and appearance
setup remain optional. Generated code still targets LuaJIT/LÖVE 11.x.

### Added

- Runtime Inspector collection categories and configurable 100–10,000 ms update
  intervals, with a native configuration picker; disabled categories receive no
  wrappers and empty collection skips the development shim.
- Inspector reconnect recovery after interrupted sockets, bounded encoding caches
  and signal-history reuse, and faster expanded store-tree construction.
- Reproducible inspector soak/reconnect, rendered zombie-game, and native expanded
  tree benchmarks, with measured results and explicit validation limits.

- `TL4076` warns when top-level `love.load`, `love.update`, and `love.draw` are
  not defined in the order LÖVE runs them. It is enabled by default; disable it
  with `[diagnostics] love_callback_order = false`.
- Runtime Inspector presents concise per-object summaries and direct store values,
  groups source links and counters under Details, and hides empty categories.

- Contextual declaration tools for local state machines, input players, stores,
  and object pools: existing previews, API references, and direct selection of
  source-matched runtime instances, including a multi-player/instance picker.
- Literal long-string `love.graphics.newShader` sources share shader uniform editor features, value and entry-point checks, and background compilation with diagnostics mapped into the original string.

- Opt-in `[shaders] warn_unsent` reports `TL2018` for read uniforms with no traced project sends, suppressing escaped/dynamic shaders and explicit initializers.

- Shader loaders report `TL2017` for missing entry points without starting a validator; unsupported macro/include sources remain conservative.

- Runtime Inspector objects show recognizable binding names and creation-site
  navigation, using source maps for Tua and generated Lua as a fallback.
- `tua shader-tools` and the optional editor setup check installed validators without loading the game; a machine-scoped glslang picker selects the fallback while LÖVE remains preferred.

- Optional LÖVE Shader setup associates workspace shader files with a dedicated language, offers GLSL highlighting installation, and restores associations while preserving later manual edits.

- The development-only Runtime Inspector now includes stores: current state,
  successful update counts and age, subscriber/watcher counts, and markers for
  fields added, changed, or removed between snapshots. Production store runtimes
  and packaged output remain unchanged.
- Shader validation falls back from LÖVE to headless `glslangValidator`, using
  generated LÖVE 11.5 headers. Select `auto`, `love`, `glslang`, or `off` in
  `[shaders]`; executable paths remain outside project configuration.

- An opt-in live Runtime Inspector selects individual development players and
  displays ECS components, active states, signal activity, and pool counts.
  Its authenticated loopback connection supports pause and manual refresh;
  an extension-owned temporary shim leaves build and release output untouched.
- `tua dev` reloads modules after their shader assets change, validates shaders
  in the running game first, and keeps the last working shader on GLSL errors.

- Shader sends report `TL2015` for proven scalar, vector, matrix, texture, and
  `sendColor` value mismatches, while preserving dynamic values and LOVE overloads.

- Run, hot-reload, and debug configurations can build once and launch named local
  multiplayer instances with per-player arguments and separate console sessions.
  Hot reload shares one watcher; debug players have independent source-mapped
  sessions and a build snapshot retained until the last player exits.
- The selected configuration's primary Play button becomes Stop while active.
  Group Stop closes all players; session Stop controls remain independent, and
  normal Run supports restarting the last group with its original arguments.
- `tua dev --no-launch` prepares hot-reload output and watches for changes without
  launching LOVE, allowing editor-managed players to share a single watcher.
- Shader uniform completion, hover, and go-to-definition share cached GLSL
  metadata in Tua and Lua, including array types, unread uniforms, both-stage
  declarations, partial names, and synchronized unsaved shader edits. A local
  declared without a value resolves to its only loader assignment, as when
  `love.load` assigns the shader that `love.draw` sends to.

- A dedicated Tua sidebar unifies project files, module exports, signal call sites,
  ECS declarations, assets, run configurations, recent sessions, and setup checks.
- Named run configurations remember the selected development, debug, hot-reload,
  or packaging action. The compact toolbar runs that configuration and opens the
  integrated game console.
- Run-session status distinguishes builds, reload requests, completed reloads,
  and failed rebuilds that leave the last good code running. The console filters
  by severity, module, and session, collapses repeats, and links errors to source.
- Project setup checks offer actions for compiler, LOVE, debugger, and source-map
  problems. A build-only command prepares output without starting the game.
- Optional contextual inlay hints reveal detail for selections, explicit type
  inspection, and Lua debugging while keeping ordinary code quiet.
- Trusted editor workspaces validate shader buffers on a separate idle worker,
  reusing LÖVE and cached results without blocking interactive requests.

- `tua check` validates referenced shader assets through an isolated LÖVE validator,
  reporting compilation failures as `TL2016` on shaders and loader calls. Configure
  `[shaders]` targets (`desktop`, `gles`) or disable validation with `validate = "off"`.

- The VS Code extension bundles the optional Indigo Carbon theme and a native
  **Set Up Tua** walkthrough for theme, layout, file icons, and hint density.
  Theme, layout, and icon presets can restore previous user settings while
  preserving later manual edits. Setup does not change settings automatically.
- Property accesses expose optional `propertyChain1` through `propertyChain4`
  semantic modifiers, allowing themes or user settings to color successive
  properties while preserving their existing semantic classifications.
- `Shader:send` and `Shader:sendColor` on a local loaded from a shader asset
  check the uniform name against the shader's `uniform` and `extern`
  declarations. A misspelled name reports `TL2013` with a suggestion instead of
  failing when LOVE runs the call.
- Sending a uniform that the shader declares but never reads reports warning
  `TL2014`. GLSL compilers remove such uniforms, and LOVE then raises
  "does not exist" at runtime.
- Uniform names built in a numeric `for` loop with literal bounds, such as
  `"light" .. i .. "Color"` or `string.format("light%dColor", i)`, are
  checked for every value of the loop. Names with a suffix are matched on both
  ends instead of by prefix only.

### Changed

- The editor toolbar defaults to compact mode, keeping Run/Stop, hot reload,
  and Debug visible while grouping secondary actions under Tua Tools. Set
  `tua.editor.toolbarMode` to `full` to restore the individual buttons.

- The formatter attaches unary minus and length operators to their operand,
  so `- n` and `# items` become `-n` and `#items`. `- -n` keeps its space.
- The formatter separates a trailing comment from the code it follows, so
  `print(1)-- note` becomes `print(1) -- note`.
- The formatter pads one-line tables, so `{1, 2}` becomes `{ 1, 2 }` and
  `{ }` becomes `{}`. Generated audio catalogs use the same style. Run
  `tua fmt` once to adopt it; `tua fmt --check` reports files that still use
  the old spacing.
- Arguments of calls opened on the same line, as in `print(lookup(`, are
  indented one level instead of one level per parenthesis.

### Fixed

- Runtime Inspector keeps object identity fields intact when snapshots reach the
  serialization budget, preventing large inspected worlds from disconnecting.

- An annotated local without a value, such as `local shader: Shader` followed by
  another statement, no longer emits invalid Lua (`TL2010`). Erasing the
  annotation keeps its line break and trailing comment.
- Module Graph, ECS Explorer, and Object Pool Explorer keep content reachable
  when toolbars grow or editor panes are short. Sprite preview controls scroll
  inside their sticky panel instead of extending below the viewport.
- Formatting a multiline shader/string or block comment now consumes code after its closing delimiter, so subsequent statements keep their correct indentation.

- Runtime Inspector keeps an Enable action in its toolbar when disabled, including
  when retained snapshots hide the welcome screen.

- Runtime Inspector updates now use separate Pause and Resume icons that follow
  the selected player, and disable when its connection is unavailable.

- The Tua Assets inspector excludes configured build output and its generated
  references, avoiding duplicate assets and unused-asset hints for build copies.

- The run configuration picker and Stop action now handle implicit editor-toolbar
  arguments correctly. Session actions resolve their live callbacks by ID.
- Sprite previews preserve playback settings and keyboard focus, replay completed
  animations, and stop animation work while paused or hidden. Invalid frames and
  unreadable images show actionable errors. Playback controls stay accessible in
  narrow panels, and error views offer a reload action.
- State-machine previews preserve graph selection and scroll position across
  refreshes. Selecting states and events retains keyboard focus, and double-click
  navigation to their source now works reliably.
- LOVE functions that take a `table`, such as `Shader:send` with a vector or
  `Shader:sendColor`, accept arrays and dictionaries instead of reporting
  `expected {  }, found number[]`.
- Parser errors for reserved keywords used as variable, function, or parameter
  names now identify the keyword and name category instead of only saying a
  name was expected. Editor diagnostics underline the complete keyword.
- Inferred unions no longer list members that are identical once string
  literals widen, so a field error on table rows such as `{ id = "a" }` and
  `{ id = "b" }` names one row shape instead of repeating it.
- An unannotated array of records infers one row type in which fields that
  only some rows define are optional. Reading such a field no longer reports
  `TL1011` for a union of row shapes.
- Checking the first value of a call such as `local x, y = project(z)` now
  narrows the other values returned with it, so `if x then print(y + 1) end`
  no longer reports `y` as possibly `nil`. This applies to checking, return
  inference, hovers, and the binary-operator lint, including for functions
  exported by modules.
- The formatter keeps a space before grouped expressions after `and` and `or`,
  including nested conditions such as `inside and (not closest or ready)`.

- When an outer table cannot be wrapped safely, the formatter keeps the line
  intact instead of wrapping an inner call under the wrong indentation
  context. Inline block comments no longer trigger repeated formatting changes.

- Wrapping table fields that start with unary minus now produces stable
  indentation in one formatting pass. A subsequent `tua fmt --check` no longer
  asks to indent those fields again; binary subtraction continuations keep
  their continuation indentation.

- Compound guards now narrow the right operand of `and` and `or`, so
  `target ~= nil and target.x > 0` type-checks. The narrowing stays within the
  expression, and guards that access a known nil value still report an error.

- Function return inference now uses the Lua/LOVE catalog, including `math.tan`,
  and preserves narrowing after an early nil return. Imported projection helpers
  retain numeric coordinates instead of producing false nil arithmetic errors;
  local hovers also show the narrowed type.

- Queued editor refreshes yield to newly arrived input between dispatches,
  preventing background bursts from delaying typing and completion.
- Editor request bursts now wait in a bounded language-server queue instead
  of failing when worker slots fill. Queued requests remain cancellable,
  document edits discard stale work, and interactive requests retain priority.
- Multiline calls inside functions with multiline parameter lists now retain
  their continuation indentation, preventing formatter output from triggering
  `TL4037`. Nested callbacks and local functions follow the same rule.
- The formatter keeps the space before a bracketed table key, so
  `{ ["end"] = 1, [2] = 3 }` no longer becomes `{["end"] = 1,[2] = 3 }`.
- A block comment that opens and closes mid-line, as in
  `local x = --[[ default ]] 1`, no longer gives the following lines a
  continuation indent.
- Wrapping a long call or table keeps the space before whatever follows its
  closing bracket, so a trailing `-- comment` or `+ offset` is no longer glued
  to `)` or `}`.
- Wrapping splits the outermost group of a long line first. A call such as
  `each({ 1, 2, 3 }, function(value) ... end)` now puts each argument on its
  own line instead of expanding the table and leaving the callback over width.
- Wrapping no longer splits a block that opens and closes on one line, such as
  `function(a, b) return a end` or `if ready then start(a, b) end`. Splitting
  it produced `)return a end` and mis-indented every following line.
- A multiline call inside a table constructor, including one inside a method
  defined in the table, indents its arguments instead of aligning them with the
  call.
- Wrapping also wraps nested calls and tables that are still too long, so one
  `tua fmt` run produces output that `tua fmt --check` accepts. Previously a
  nested call was wrapped only on the next run.
- Source files that start with a UTF-8 byte-order mark now parse instead of
  failing with `unexpected character`. `tua fmt` removes the mark.

## [0.4.1] - 2026-10-25

### Release summary

Tua 0.4.1 fixes intermittent audio voice stealing when multiple sounds start
in the same update. Equal-priority voices now follow play order, so the oldest
handle is consistently released even when voice records are reused.

#### Highlights

- Equal-priority voice stealing is deterministic within a single update.
- Reused pooled voices receive a fresh place in the play order.
- Regression coverage forces reversed candidate order and repeated reuse.

#### Upgrade notes

No source or configuration changes are needed when upgrading from 0.4.0.
For upgrades from 0.3.0, follow the 0.4.0 migration notes in the full changelog.

### Fixed

- Audio voice stealing deterministically selects the oldest equal-priority
  voice, including voices started in the same update and reused pooled voices.

## [0.4.0] - 2026-10-25

### Release summary

Tua 0.4.0 hardens project file handling, tightens type checking, and improves
Lua interoperability and editor reliability.

#### Highlights

- **Safer project commands:** packaging, asset cleanup, hot reload, formatting,
  and completion statistics reject symlinked write destinations. Generated
  files publish through temporary files, and packages exclude stale outputs.
- **Stronger checking:** dictionary reads include `nil`, invalid primitive
  operations receive diagnostics, and source complexity and size limits reject
  oversized inputs.
- **Better Lua and editor support:** Lua files can import bundled Tua runtimes;
  type completion and quick fixes can add project type imports.
- **More reliable development:** analysis snapshots share immutable file data,
  module caches track content changes, and the editor can stop running LOVE games.

#### Upgrade notes

- Guard dictionary lookups or supply defaults before using their values.
- Fix primitive operator errors reported as `TL1003`.
- Use real directories for generated output; files outside the current build
  inventory are no longer included in packages.
- Split inputs that exceed documented size or complexity limits. Rename can
  refuse names occupied in another scope; choose a fresh name.

### Compatibility and hardening

This minor release tightens checking and filesystem isolation. When upgrading
from 0.3.0:

- Guard dictionary lookups or provide defaults before using their values.
- Correct primitive arithmetic and comparison type errors reported as `TL1003`.
- Replace symlinked generated-output destinations with directories inside the
  project. Custom files in build output are preserved on disk but are excluded
  from packages unless they belong to the current build inventory.
- Split sources that exceed the documented nesting, expression, or input-size
  limits. Rename may refuse an occupied name even in a disjoint scope; choose
  a fresh name.

- Analysis snapshots share immutable per-file records to reduce editor memory
  and copy cost. Performance gates collect 20 samples and enforce separate warm,
  contended and sampled-memory limits, including larger project fixtures.

- Source/configuration reads enforce 8 MiB/1 MiB limits. Shared analysis rejects
  projects exceeding 128 MiB of source inputs or 20,000 source files and reports
  a diagnostic instead of retaining stale results for rejected files.

- Formatting, build outputs and archives publish through sibling temporary
  files. Platform bundles finish staging before replacing the previous release,
  with rollback if publication fails.

- Module export caches compare source contents, and hover documentation no
  longer falls back to reading another file outside the analysis snapshot.

- Output guards reject parent traversal and Windows reparse points, including
  junctions. The security model now states the concurrent-filesystem boundary.

- Dictionary reads now infer `Value | nil` in checking and editor analysis.
  Migration: guard the result or supply a default before using it as `Value`.

- Successful separate-output builds reconcile owned files and packages exclude
  obsolete outputs, so deleted modules and assets no longer ship accidentally.

- Symbol rename rejects occupied replacement names to prevent local/global
  capture and field collisions in affected files.

- Known invalid primitive operators now report `TL1003`, including operations
  inside conditions and on unions that need narrowing.

- Recursive source complexity is bounded before parsing, preventing deeply
  nested source and long operator chains from aborting the compiler.

- `tua init` rejects symlinked destinations before creating or appending files.

### Added

- Plain Lua files can now explicitly import Tua's bundled runtimes with normal
  `require(...)` calls. These imports are typed, preserve domain-specific
  inference for Stores, state machines, input, audio, and object pools, avoid
  false missing-module diagnostics, and cause both regular and in-place builds
  to emit the required runtime and its transitive dependencies.

- Standard diagnostics now warn about unused type-only imports and private type
  aliases. Exported types, re-exports, classes, underscore-prefixed names, and
  transitive dependencies of used types are exempt.

- **Tua: Stop LOVE Project** now terminates the active run task, and the editor
  title swaps its Run button for a Stop button while the game is running.

- Type completion can now discover exported project aliases and add the
  required `import type` declaration. Unknown-type diagnostics offer matching
  quick fixes, while existing named imports, namespaces, equivalent module
  specifiers, and type re-exports are reused.

- Input players can opt into allocation-free pointer tracking with
  `pointer = true`. `pointer()` returns the cached mouse position,
  `pointerDelta()` returns movement since the previous update, and mouse
  movement participates in active-device detection. Disabled instances do not
  poll the mouse position.

### Changed

- Trusted CI now runs emitted Lua and bundled runtime fixtures on LuaJIT,
  audits the locked Rust dependency graph with RustSec, and runs scheduled fuzz
  campaigns against source and project-configuration parsing. External GitHub
  Actions are commit-pinned and receive weekly dependency update proposals.

- Release jobs now execute each native binary before packaging and publish
  GitHub build-provenance attestations for standalone archives and platform
  VSIX packages in addition to checksum manifests.

### Security

- Packaging, asset-pipeline stale cleanup, hot-reload output, completion-stat
  persistence, and in-place formatting now reject filesystem paths that cross
  symbolic links instead of writing or deleting through project-controlled
  links.

- The extension publishing toolchain no longer resolves the high-severity
  vulnerable Azure authorization-flow dependency reported by `npm audit`.

- The publishing toolchain also pins a patched UUID dependency while retaining
  the Azure authentication version that avoids that authorization-flow issue.

### Fixed

- Plain Lua modules that use LuaJIT `goto`, labels, or number suffixes now
  parse for typed `require`, instead of silently losing every inferred export.
  Tua source still does not accept `goto`.

- Requiring a plain Lua module that does not parse now reports a `TL1013`
  warning naming the first syntax error, instead of silently treating the
  module as untyped.

- Multiline `return` values, other expression lists split after a comma, and
  expressions split after `..`, a comparison, or `not` now keep their
  continuation indentation, so formatted code no longer triggers the
  multiline-statement layout warning. Continuation lines that start with an
  operator, `and`, `or`, `=`, a method or field access, or a type-union `|`
  also keep their indentation, and `for` loops whose header spans several
  lines keep their body indented.

- Malformed `tua.toml` input that triggers an internal dependency panic now
  produces a normal configuration parse error instead of terminating Tua.

- Accepting completion after a typed prefix now replaces that prefix instead
  of appending the full candidate, including asset paths and input sources such
  as `key:`.

- Multiline calls nested inside callback and control-flow blocks now retain
  their continuation indentation, so formatted code no longer triggers the
  multiline-statement layout warning.

- Editor diagnostics that identify a variable or name now underline the whole
  identifier instead of only its first character.

- **Tua: Run LOVE Project** now focuses its dedicated task terminal and keeps
  game stdout and stderr there instead of duplicating `print()` output into the
  Tua language-server channel.

- Contextual callback typing now follows function-valued fields through
  required module tables. In particular, a Store nested in a shared module
  infers the `state` parameter of `update(function(state) ... end)` without a
  repeated type annotation.

- Completion now keeps using the last valid semantic facts during incomplete
  edits, including the fast identifier and member-access paths used on each
  keystroke. Ordinary type errors no longer suppress suggestions elsewhere.

## [0.3.0] - 2026-10-22

### Changed

- `tua init` and **Tua: Initialize Tua Project** now create or extend
  `.gitignore` with the generated `build/`, `dist/`, and `.tua/` directories
  while preserving existing entries.

- Public documentation now focuses on supported language, feature, and tooling
  workflows. Contributor benchmarks, evaluation methodology, and implementation
  plans moved to a dedicated internal documentation index.

- Documentation navigation now separates the core Language guides from a
  dedicated Features section for Tua's game-focused APIs and runtimes.

- Formatter configuration now supports `indent_style = "spaces" | "tabs"`
  and `line_ending = "lf" | "crlf" | "preserve"`, including language-server
  and VS Code overrides.

- The formatter now applies canonical spacing around arithmetic, comparison,
  concatenation, and function-type arrow operators while preserving unary
  signs, scientific notation, and varargs.

- Formatter `quote_style` now accepts `single` and `double` in addition to
  `preserve`, with matching TOML, language-server, and VS Code configuration.

- Added contextual command help such as `tua init --help`, and clarified in
  generated configuration that `diagnostics.rules` controls the standard set
  while the individual switches are additional opt-in checks.

### Fixed

- Inline anonymous function arguments no longer leave stale formatter state
  that can dedent the closing parenthesis of a later multiline call.

- `format.indent_width` and `format.line_width` now consistently reject zero
  in `tua.toml` and ignore invalid zero-valued LSP overrides, matching their
  schema and VS Code constraints.

- Long table literals wrapped inside calls and index expressions no longer
  gain an invalid-looking gap before `{`, and automatic call/table wrapping is
  now covered by second-pass idempotence checks.

- Formatting now preserves every byte of multiline string and block-comment
  bodies, including code-like text and escaped multiline short strings, and
  line-width decisions no longer count UTF-8 bytes as separate characters.

- Multiline function signatures now align their closing parenthesis with the
  declaration, while parenthesized and continued `if`/`elseif`/`while`
  conditions retain canonical spacing and correctly indent their bodies.

- LuaCATS emission now resolves selected and namespace-qualified imported type
  aliases into self-contained structural annotations instead of leaking
  Tua-only names such as `Types.Game` into generated Lua.

- Nilable mutable state now narrows after terminating guard clauses such as
  `if not piece then return end`, across checking and semantic inference, and
  later assignments correctly invalidate the postcondition.

- Prevented transient type-mismatch squiggles while related project files are
  opened or updated by deferring import-dependent mismatches to the
  project-aware diagnostic pass.

- Added opt-in `unknown_record_fields` diagnostics (`TL4074`) for typo-prone
  writes such as `game.socre = 10` on known record shapes, while preserving
  gradual table mutation by default.

- Module constructors now preserve selected imported return aliases and nested
  literal-union contracts consistently across checking, hover, and completion.

- Indexing an annotated array of imported literal unions now retains its item
  contract when the result is assigned to an unannotated local.

- LSP profiling and smoke helpers now compute correct cursor positions after
  multiline source fragments, preventing misleading completion and signature
  results in developer-experience trials.

- Array literals returned through namespace-imported declaration aliases now
  resolve their record element contracts before structural checking.

- Named functions with an explicit parenthesized return list now check each
  returned Lua value against its matching slot instead of treating the whole
  list as one tuple-valued result.

- Accessing a missing member on a statically resolved module table now reports
  `TL1012` before a call can fail on `nil` at runtime. Unresolved modules,
  dynamic `__index` proxies, `any`, and shadowed locals remain permissive.

- Corrected the native typing documentation to stop advertising LuaCATS
  `[T, U]` tuple syntax in `.tua` annotations; fixed-length positional table
  types remain available only in LuaDoc interop today.

- The formatter now preserves UTF-8 text in strings, long-bracket text, and
  comments instead of expanding each non-ASCII byte into mojibake on every
  formatting pass.

- Corrected the generated LOVE catalog for `love.window.setMode`: its `flags`
  table is optional in checking, completion, hover, and signature help, matching
  LOVE's supported two-argument form.

- Malformed static imports now produce one project diagnostic instead of
  overlapping lowering and module-graph reports with different ranges and
  severities.

- `unused_assignments` now performs source-order dead-store analysis. It
  reports unused initial values, overwritten reassignments, parameters replaced
  before their first read, and final unread assignments while remaining
  conservative across conditional paths and preserving right-hand-side effects.
- Field, index, method, and call operations on unions now require every union
  member to support the operation. Unsafe access such as `Player | nil` field
  reads and calls now report `TL1011`; control-flow narrowing keeps valid
  guarded access working.
- Hot-reloaded module functions now keep referring to the preserved module
  table. Conventional `local M = {}; function M.update() ... end; return M`
  modules previously received the new function bodies, but those functions
  mutated a newly loaded private table instead of the table held by callers.
- `tua dev` now replaces its reload signal correctly on Windows. Windows does
  not let `rename` overwrite the previous signal file, so the second successful
  rebuild previously stopped the dev loop.
- `return tonumber(text) or 0` and other returned expressions of unknown type
  no longer report "expected number, found nil". The return check treated an
  unknown type as `nil`; it is now dynamic, as it already was for locals.
- Calls assigned to an unannotated local, such as
  `local cam = camera.new({ style = "orbit" })`, now have their arguments
  checked when the callee comes from another module. The local's type was
  taken from the project environment without evaluating the call. The
  `project-model` example's `legacy.lua` annotation, hidden by this gap, now
  says `string`.
- Trailing LuaDoc parameters marked optional, as `---@param name? T` or
  `---@param name T?`, can now be omitted. Every annotated parameter was
  previously required, so `Camera.new()` against `---@param options? Options`
  reported an argument count error.
- Calls after the first in a chain are now checked. Misuse such as
  `builder():add("two")` or `love.graphics.newImage(path):setFilter("bogus")`
  was previously accepted, and the chain took the first call's result, so
  `newImage(path):getWidth()` was typed as an `Image` instead of a `number`.
  An unknown link still leaves the rest of the chain dynamic.
- Multi-line LuaCATS aliases (a bare `---@alias Name` followed by
  `---| member` lines) now declare their union. They were previously dropped,
  so every value typed with them became `any`.
- Literal parameter types such as `---@param mode "fill" | "line"` now keep
  their contract when the function is used from another module. Inferred
  widening previously turned them into `string`, so a misspelled mode passed
  checking.
- Fixed method calls on the result of a required module function, such as
  `tween.to(box, 1, { x = 10 }):ease("quadout")`, reporting a false argument
  count error. The checker treated the inner `to(...)` as a `:` call and
  counted the module table as an extra `self` argument.
- Array bounds checks such as `values[index] ~= nil` are no longer reported as
  impossible. Ordinary `T[]` indexing keeps its ergonomic `T` contract, while
  unshadowed `rawget(values, index)` now infers `T | nil` in checking, function
  return inference, and hover.
- `TL4031` no longer reports local functions that escape through a module
  return, including nested export tables, conditional returns, returned local
  module tables, and functions assigned to their fields. Private callbacks that
  are only stored internally remain reportable.
- The formatter now indents split `if`, `elseif`, `while`, and `until`
  conditions, including comments and CRLF input, without producing its own
  `TL4037` continuation-layout warning.
- Standard-library calls such as `math.sqrt(...)` now retain their return types
  inside checked function bodies. This prevents valid branched multi-return
  functions from reporting inferred `nil` values on later return paths. The
  `math.random` catalog signature now also types both optional bounds as
  numbers, and unannotated catalog parameter names remain permissive instead
  of being misread as type aliases.
- VS Code Extension Host launch profiles now build the executed extension
  bundle before launch, emit source maps for JavaScript breakpoints, and stage
  the bundled server through a cross-platform Node script that selects `tua`
  or `tua.exe`. Normal F5 launch no longer runs the full extension check. A
  launch-config smoke check prevents missing tasks, stale `src` out-file
  mappings, and broken Unix or Windows staging from returning.
- Fixed the Phase 3 production evaluator retaining target-file scope facts from
  text after a simulated cursor. Every scenario now queries with the same cold
  fallback available during forward typing, and the evaluator no longer applies
  a second tune-only filter after the production predictor returns.
- Statistical inline completion no longer copies warmed analysis into the
  semantic last-good cache or changes hover/menu recovery behavior. Scope facts
  use original Tua coordinates, remain independently bounded, and degrade bare
  identifiers after a changed boundary to slots instead of abstaining. Decoder
  overflow, cancellation, and deadline exhaustion now fail closed; incomplete
  candidates are not returned.
- Statistical-only corpus builds no longer retain Phase 2 exact continuation
  tables, callback data, or Lua-file tables. Query caps select Tua evidence in
  deterministic path order, independent of background adoption order, and
  two-file support is required at the context order that chooses each token.
- The VS Code integration test API now requires both Extension Host test mode
  and an explicit test environment opt-in. Extension Host coverage also checks
  that the client declares its combined inline provider during initialization.

- Fixed the inline-completion evaluator loading manifest project directories
  through a file-oriented config search. Configured source and output roots are
  now honored, so generated Lua no longer leaks into tuning corpora or
  duplicates its Tua source. Corrected Phase 1–3 tuning results replace the
  contaminated reports; held-out and external sets remain unread.
- Deterministic inline completion now refuses files above its parse cap
  before scanning them for recall, instead of scanning up to 256 KiB and then
  discarding the result at validation. Refusals are counted as
  `skippedOversized` in LSP statistics and evaluator reports, and the size
  limit is documented.
- The Phase 1 gate now binds evidence to the code it measured. Representative,
  diagnostics-comparison, completion, editor-replay, and evaluator reports
  record their commit and dirty state, and each passed prerequisite names its
  artifact and revision. The gate check rejects evidence from a dirty tree or
  from before a later change to shipped code, harnesses, or benchmark inputs.
  Earlier evidence carried no revision, so those prerequisites are pending
  until rerun.
- Each Phase 1 prerequisite is now decided by a named check in its report
  rather than by the whole report passing. Completion performance uses a new
  `make profile-completion-phase1-gate` with exactly 5% tolerance instead of
  the ordinary profile's 1 ms floor. A new `inline_contended_delivery`
  prerequisite requires contended request age within the extension's 250 ms
  timeout. The validation parse distribution is now read from the evaluator's
  tuning run of the production host rather than a handful of representative
  requests, and the menu-replay and cache-hit evidence state what they do and
  do not show.
- Phase 2 project retrieval is parked. With corrected tuning data it adds no
  suggestion over Phase 1, so its held-out data stays unspent and its code
  stays behind the hidden switch, doing no work while disabled. The plan
  records what would unpark it and when to remove it instead. Its production
  evaluator now resolves modules with the real loaded project model, matching
  the LSP, and the conservative candidate keeps directly required modules even
  when they share the active file's directory. Required-module evidence is
  reported separately and cannot be diluted by unrelated project matches.

### Added

- Added project-opt-in lint policy for high cyclomatic complexity (`TL4070`),
  literal-zero division (`TL4071`), failed sequential swaps (`TL4072`), and
  mixed array/map table literals (`TL4073`). Complexity uses a configurable
  maximum; all four remain disabled by default and under `tua lint --strict`.

- Added `TL4068` for discarded results from resolved `---@nodiscard` functions
  and module exports. Assigned, returned, nested, unresolved, and dynamic calls
  remain valid.
- Added conservative standard diagnostics for comparisons between separate
  fresh table or function values (`TL4064`), identical direct `if`/`else`
  branches (`TL4065`), unexplained empty control-flow or named-function bodies
  (`TL4066`), and loops that unconditionally stop on their first iteration
  (`TL4067`). Comments and conventional callback or no-op names preserve
  deliberate empty stubs.
- Unused-symbol analysis now reports unused generic/numeric loop bindings
  (`TL4005`) and unused varargs (`TL4006`), while preserving the `_` prefix
  exemption for intentionally unused named bindings.
- Added `TL4069` for static module references that resolve to one file but use
  different final Lua `require` keys. Module resolution, import lowering, and
  this diagnostic now share the same runtime module-key fact, avoiding false
  positives from child-relative `import` spelling.
- Added enabled-by-default `TL4061`/`TL4062` diagnostics for Lua's ambiguous
  newline-call and table newfield-call syntax, with intent-dependent `;` and
  `,` editor fixes that are excluded from safe fix-all.
- Added `TL4063` for accidental unscoped module-global writes in `.tua` files.
  Configured globals, builtins, qualified LÖVE callbacks, explicit `_G` writes,
  and ordinary `.lua` files remain permissive.

- Exact-code diagnostic severity policy through `[diagnostics.severity]`, with
  `allow`, `hint`, `info`, `warning`, and `error` levels shared by CLI and
  editor diagnostics. `tua check --deny-warnings` provides an explicit strict
  CI gate.

- Added `examples/starfall`, a small complete game that uses the built-in
  `Camera` and `tween` modules with `input`, `stateMachine`, `objectPool`,
  and `vec2`, and is set up for `tua dev` and `tua package`.
  `make smoke-starfall` plays a scripted round in LOVE and quits.
- Added the VS Code commands **Tua: Run LOVE Project With Hot Reload**, which
  runs `tua dev` in a task, and **Tua: Package Game...**, which builds a
  `.love`, fused Windows, or fused macOS package. The new
  `tua.love.windowsRuntime` and `tua.love.macosApp` settings hold the LOVE
  runtimes used for fused builds; when empty, the command asks for one.
- Added `tua dev`, which watches and rebuilds like `tua watch`, starts LOVE on
  the output, and hot reloads the running game. Changed modules are swapped
  into their existing tables so game state survives, `main` and `conf`
  changes restart the game, builds with errors never reach it, and errors in
  `love.update` or `love.draw` show an overlay until a fix is saved instead
  of ending the session. Packages never include the development hook.
- Added `tua package`, which builds the project and writes a reproducible
  `dist/<name>.love`. `--target windows` and `--target macos` also fuse a
  standalone game with a LOVE runtime passed to `--love`: a Windows folder with
  the fused `.exe` and LOVE's DLLs, or a renamed macOS `.app`, signed ad hoc
  when packaged on a Mac. Source maps, Tua sources, and configuration stay out
  of the archive.
- Added the built-in `tween` module, rxi's flux with LuaDoc types. Like
  `ecs`, it needs no `require`: using it emits one and `tua build` copies the
  runtime. Easing names, tweened values, and `dt` are checked from the
  runtime's own annotations.
- Added the built-in `Camera` module, a 2D camera for fast iteration. It
  follows a target through `lockon`, `platformer`, `topdown`,
  `topdowntight`, or room-by-room `screen` deadzones, with frame-rate
  independent smoothing, look-ahead, world bounds, zoom, rotation,
  trauma-based shake, pixel-perfect rounding, split-screen viewports, and
  screen/world conversion. Games with more specific needs write their own.
- Added a permanent game-scale regression fixture that checks and builds a
  1,000-projectile typed simulation, runs its emitted Lua when an interpreter
  is available, bounds steady-update allocation growth, and exercises module
  completion, hover, definitions, and references across exported game types.
- Added a production-safe, default-off Phase 3 statistical inline-completion
  source for Tua. It reuses the immutable project corpus and speculative
  request lane and adds bounded token tables and compact scope facts. When
  statistical completion is enabled without hidden Phase 2 exact retrieval,
  corpus builds omit original-line continuation tables. Matching cached scope
  facts improve identifier classification; cold files and changed suffixes use
  conservative bound slots without triggering analysis. The predictor requires
  two distinct files at the deciding context order to support each token and passes
  candidates through the existing deadline, cancellation, VFS freshness,
  suffix, and parse-delta checks. The extension exposes it as the explicitly
  experimental `tua.completion.inline.sources.statistical` setting. Corrected
  leakage-safe tune-only production-path evidence improves combined
  correct-prefix precision from 0.728 to 0.735 with zero incorrect statistical
  characters, but only six scenario suggestions at three independent cursors,
  so it remains off by default and no held-out or external set was spent. A
  statistical-on representative LSP profile passed every resource/contention
  check with no stale results and at most 1.348 ms core p95 on fixtures where
  the predictor ran.
- Added standard LSP 3.18 `textDocument/inlineCompletion` support as an adapter
  over the same core query and newest-wins speculative lane used by Tua's
  custom request. Standard clients receive portable ranges and snippet
  `StringValue`s without internal source or ranking metadata. The Tua VS Code
  extension declares its combined local/Ollama provider during initialization,
  so the server suppresses duplicate standard-provider registration for that
  client. The VS Code
  status now lists enabled deterministic sources, and local observational
  counters migrate to v2 with separate project-statistical returned/accepted
  counts; they store no source text and do not affect ranking.

- Added a reproducible Phase 1 diagnostic-freshness comparison for
  deterministic inline completion. The representative harness can run a
  pre-Phase-1 binary in compatibility mode, alternates it with the
  inline-enabled candidate on identical generated fixtures, disables
  asymmetric internal profiling, and gates pooled p95 latency from 100
  content-bound edits per fixture. The comparator fails closed on fixture,
  workload, sample-count, or inline-coverage drift.
- Added the original Phase 3 evaluator experiment behind tua-core's
  `test-fixture` feature. Its raw and held-out model machinery remains
  evaluator-only and uses immutable target-file-held-out models,
  collision-free token keys, alpha-renamed identifier slots, bounded
  Jelinek-Mercer decoding, and a tested token renderer under explicit source,
  context, memory, cancellation, and deadline limits. New tuning and smoke Make
  targets compare the raw predictor, a pinned Tua-only high-confidence
  candidate, its incremental contribution after Phase 2 abstains, and a Phase
  2-first fallback. Reports add independent cursor counts that collapse
  scenario variants for the minimum evidence floor while leaving quality
  metrics scenario-weighted. A fail-closed, paired Phase 2-versus-combined gate
  contract now pins languages, contexts, score, incremental quality, utility
  gain, regressions, and latency before any frozen data is read. The checker is
  wired into the future gate branch and rejects eligible enabled-language data
  without a matching contract. The command accepts only named
  manifest tune/smoke sets and hard-refuses held-out, external, and ad-hoc paths.
  The default-off production source described above reuses the model primitives
  through the bounded host query instead of compiling the evaluator's held-out
  views into the LSP or extension. A separate committed synthetic smoke set now
  crosses the pinned confidence filter and runs under `benchmark-smoke`; its
  Make check
  and a focused assertion fail if the filtered source becomes a no-op or if
  any synthetic suggestion stops being an exact continuation, without
  changing the Phase 1 smoke baseline.

- VS Code now exposes **Tua: Toggle Deterministic Inline Completions** for the
  existing default-off workspace gate. Its inline-completion status reports
  `Local`, `Ollama`, `Local + Ollama`, or `off` instead of presenting every
  mode as Ollama. Source-free deterministic counters separately record items
  returned and accepted for semantic and current-file sources; the counters
  store no completion text, are persisted in 30-second batches with shutdown
  and reset flushes, and do not affect generation or ranking. Ollama's former
  `shownSuggestions` counter is reported more accurately as
  `returnedSuggestions`, with existing local counts migrated intact.
- Added a hidden, disabled-by-default Phase 2 project-retrieval source for
  deterministic inline completion. It uses monotonic effective-source versions
  scoped to a VFS lineage, a background-only module resolver supplied with the
  already-loaded project model, and collision-checked immutable exact-prefix
  tables under explicit source, query, file-count, and 16 MiB corpus caps.
  Edits only advance the VFS version and coalesce per-file rebuilds for 300 ms;
  workers build at most 16 files per batch, and the coordinator adopts results
  only when their lineage, eligibility generation, and source versions remain
  current. Base remerges and disposal of replaced corpora also stay off the
  coordinator's latency-sensitive path. Corpus lifecycle, memory, cancellation,
  and rejection counters are reported by `tua/cacheStats` and `tua/health`.
  The request-time source follows the tune-only conservative policy: it runs
  after semantic and current-file sources, only in comma, operator, and other
  contexts, after six non-whitespace prefix characters, and requires two
  supporting project matches before returning their common prefix. Same-folder
  and bundled-corpus evidence are excluded. Per-file callback declarations are
  indexed for later duplicate suppression, but callback generation remains
  deferred until it is evaluated. The server recognizes the internal
  `sources.project` switch for integration testing, but the VS Code extension
  does not contribute or document that setting. No Phase 2 held-out or external
  gate has run, so project retrieval is not release-approved.
- Experimental deterministic inline completion can now suggest one locally
  validated ghost-text item from Tua's existing statement snippets or repeated
  lines in the current file. It is opt-in through
  `tua.completion.inline.enabled`; semantic snippets and current-file recall
  have separate source switches. Requests are debounced, version-bound,
  and cancellable. After the 65 ms debounce, the extension gives the local
  backend 250 ms to respond; expiry cancels the linked request and abstains
  without falling through to Ollama. Candidate generation and validation use a
  10 ms core deadline, including a pre-parse check that abstains when the
  remaining budget is insufficient; queue, protocol, and end-to-end latency are
  measured separately. The deterministic query never builds an analysis
  snapshot, runs the checker, contacts a network service, or persists source
  patterns. With the publicly exposed Phase 1 sources, it reads only the active
  document; the hidden Phase 2 project experiment instead reads its immutable
  in-memory corpus and live VFS versions. The unified VS Code provider tries the
  deterministic backend first when it is
  enabled and uses the separately opted-in loopback Ollama backend only when
  that backend is disabled, returns no candidate, or is unsupported by an
  older server. Transient local cancellation, stale-document, and capacity
  failures abstain instead of starting model work. This first phase has no
  publicly enabled project corpus, cross-project history, n-gram generation,
  or multiline
  recall. Disabled and malformed requests do not enter the speculative queue;
  a panicking speculative request returns an internal error without killing
  the worker, and newest-wins cancellation suppresses superseded results.
- Developer-only menu replay capture can record the real VS Code
  `selectedCompletionInfo` state for Phase 1 evaluation. It is inactive unless
  both `TUA_INLINE_REPLAY_ROOT` and `TUA_INLINE_REPLAY_CAPTURE` are set, accepts
  records only while `tua.completion.inline.enabled` is on, accepts only files
  below that dataset root, and writes local JSONL containing
  dataset-relative paths, normalized source hashes, positions, document
  versions, edit delays, menu state, and the selected completion text and range
  when present. Selected text can retain source-derived names, so captures
  should be treated as potentially sensitive local evaluation data. CRLF
  documents hash the evaluator's canonical LF scenarios. The offline evaluator
  ingests it with `--menu-replay`, matches
  the edited-document hash and position to an exact evaluation scenario,
  rejects invalid records, reports unmatched edits, and splits Phase 1 results
  by real menu-open and menu-closed state. Nothing is uploaded.
- Added `make inline-editor-replay`, a macOS-only real-editor harness that uses
  VS Code's editor API for exact, per-character, hash-pinned `.tua` tuning
  scenarios and Chromium DevTools Protocol to observe the actual suggestion
  widget. It triggers Tua's inline provider and replays the local captures
  through the evaluator. Isolated Code
  profiles run under `sandbox-exec`; every extension host must prove loopback
  access and denied direct outbound access. A delayed mock-server case also
  proves that the provider sends a linked `$/cancelRequest` around its 250 ms
  timeout. Widget, capture, evaluator, cancellation, or isolation drift fails
  closed, and held-out/external data is never evaluated. Each successful replay
  also requires one or more expected deterministic source-counter increments
  around the captured request, with no return from a competing local source.
  This distinguishes a Tua result from identical text that
  VS Code may already show through suggestion preview. Evidence records native
  preview overlap, the Code build, host platform/architecture, repository
  revision, and artifact hashes; stale outputs are invalidated before startup
  and successful artifacts are atomically written with owner-only permissions.
  Tua now defaults `editor.suggest.preview` to `true`, so a selected menu item
  can be extended as ghost text. A unit test guards the product default, while
  the isolated replay workspace pins the same value for reproducible evidence.
  It does not force `.lua` files into Tua language mode because the
  production provider is not registered there.
  The reviewed clean-tree run matched all four curated tuning captures and
  cancelled delayed local work after 251 ms without rendering its late result.
- VS Code integration fixtures now preseed deterministic inline-completion
  settings before extension activation and wait for asynchronous editor-group
  switches, removing configuration and focus races on current Code builds.
- An offline evaluator for local inline completion (Phase 0 of the local
  inline-completion plan) measures candidate sources against real projects
  before any of them ships: precision, characters saved, wrong characters,
  latency, complete-parse cost, warm-up cache hit rates, and memory, by
  language, scenario, menu state, cursor context, and source.
  `make inline-eval` runs the tuning sets, `make inline-eval-smoke` gates CI on
  committed fixtures, and `make inline-eval-holdout` and
  `make inline-eval-external` check held-out and pinned third-party projects
  against committed, dataset-specific language thresholds and an exact pinned
  Phase 1 source configuration. The evaluator can require repeated support for
  full line-recall continuations while limiting one-off matches to a single
  token, allowing precision and coverage to be tuned independently.
- The representative LSP profile now emits schema-version-2 deterministic
  inline measurements: queue, worker-execution, and core-backend spans;
  scheduler-dispatch-to-response latency; client-observed request age
  after edits; cache and validation parse counters; and first diagnostics
  publication after an edit. Separate configurable budgets fail the profile on
  core/backend cost, server or end-to-end stalls, or diagnostics freshness
  without conflating those measurements with the offline evaluator's
  backend-only latency. The aggregate Phase 1 target runs representative
  fixtures with independent strict 10 ms limits for dispatch-to-response
  latency, worker execution, and core/backend work plus a 1,500 ms contended
  request-age ceiling before it checks every recorded phase prerequisite.
- A `VectorLength` standard lint rule (`TL4060`) warns when `#` is applied to a
  built-in `Vec2`. With LuaJIT's JIT off, as in LÖVE on Apple Silicon by
  default, vectors are plain tables and `#v` is `0`; the warning names the
  replacement, such as `v.length`, and the editor offers it as a quick fix.
- Leaf sprite players can add their current frame and complete transform to a
  caller-owned `SpriteBatch` with `addToBatch`, enabling explicit bulk drawing
  without changing normal draw order or nested-sprite behavior.
- Unannotated Lua modules now retain richer inferred runtime surfaces through
  `require`, including root function modules, anonymous factory return shapes,
  multiple returns, nested table assignments, safe table aliases, conditional
  fields, and common `setmetatable` constructor instances.
- Opt-in `math` and `love.math` game helpers provide `tau`, interpolation,
  clamping, remapping, rounding, smoothing, sign, and byte-to-LOVE `rgb` and
  `rgba` color tables, with typed editor support and per-file emission only
  when referenced.

### Changed

- Literal missing `require` and static `import` targets are now reported by
  default, while dynamic module names remain permissive. Malformed static
  imports remain correctness diagnostics; ambiguous candidates and module
  cycles stay opt-in through `bad_requires`.
- `tua lint --strict` no longer enables `uncalled_local_functions`. That rule
  only recognizes direct call syntax and predictably flags callback, signal,
  ECS, and event-handler uses, so it remains available as an explicit opt-in
  with its existing configuration key.

- `tua check` now fails on errors while still printing non-blocking diagnostics;
  `tua lint` fails on configured warning and error diagnostics. The inert
  `wrong_argument_count`, `parameter_type_mismatches`, and
  `return_type_mismatches` settings and never-emitted TL4009/TL4016/TL4017
  codes were removed. Function contracts remain TL1003/TL1004 type diagnostics,
  and removed settings produce an actionable migration error.

- `TL1004` now explains the common case of a method called with `.` instead of
  `:`. When a dot call is short of arguments, the method's first parameter is
  `self`, and the receiver can be passed as that `self`, as with
  `ship.steer(1)` on an instance from another module, the message ends with the
  colon call to use, such as ``call it as `ship:steer(...)` ``. The class
  example in the language guide uses the colon form, which stays correct when
  a class moves to another module.
- The bundled state-machine runtime now rejects unavailable events before
  building callback arguments, precomputes event-specific callback and async
  state keys once per transition closure, and caches per-state callback names.
  Handlers receive their arguments directly instead of through a packed table,
  and the transition phases recurse through a fixed-arity step, so LuaJIT can
  compile them. Transitions without extra arguments no longer allocate. In the
  included macOS arm64 LOVE 11.5.0 microbenchmark, a transition dropped from
  about 265 ns to 6.5 ns with the JIT on and from about 320 ns to 280 ns with
  it off. Extra arguments are now forwarded by count, so trailing `nil` values
  reach every callback, including after a deferred transition resumes. Valid
  synchronous, deferred, resumed, interrupted, and cancelled transition
  behavior is otherwise unchanged.
- Generated sprite sheets now share their precomputed marker-frame index across
  players, while child traversal uses an ordered instance array instead of
  repeating sheet-name lookups. Players created from animations of the bundled
  anim8 runtime, in generated and hand-written sheets alike, now share the
  source animation's read-only frame, duration, and interval arrays instead of
  copying them; each player still owns its timer, frame position, status, and
  flips. Code that edited a player's `frames`, `durations`, or `intervals` in
  place should replace the animation instead. Animations from replacement
  anim8 runtimes retain the public clone path. In the included macOS arm64
  LOVE 11.5.0 benchmark over 2,000 players, compared with the runtime before
  these sprite changes, construction memory fell from about 4.7 KB to 2.5 KB
  per player. With the JIT disabled, construction was about 6.3x faster, nested
  updates 1.16x, and leaf draws 1.6x; with the JIT enabled, they were about
  5.9x, 2.4x, and 2.3x faster. These figures are platform- and
  workload-specific; `make profile-sprite-love` compares another revision
  locally.
- Leaf sprites now pass their transform directly to anim8, avoiding redundant
  graphics push, translate, rotate, scale, shear, and pop calls. Nested sprites
  retain the graphics-stack path so children continue to inherit their parent
  transform. Fallback tables for custom, incomplete sheet structures are also
  reused, while compiler-generated sheets continue to provide their own.
- The bundled object-pool runtime now uses an explicit free-stack count and one
  identity-state table instead of Lua's table-length search plus separate
  ownership and activity maps. Warmed acquire/release cycles remain
  allocation-free while retaining foreign-object, duplicate-release, reset,
  prewarm, disposal, and capacity behavior.
- The bundled signal runtime now emits directly from a stable listener version
  instead of copying the listener list for every event. Subscribing or
  unsubscribing during an emit uses copy-on-write, so the active emit keeps its
  original listeners while nested and later emits see the updated version.
- The bundled audio runtime now caches each effective bus gain across an
  update, tracks the active voice count without building temporary lists, and
  publishes its control store only when the active count or music state
  changes. Idle `audio:update(dt)` calls no longer allocate per-frame bus
  cycle tables, active-voice lists, or mutator closures, and audio subscribers
  are no longer awakened every frame when their observable state is unchanged.
- The bundled store runtime no longer copies an entire state table for
  unobserved or watcher-only updates. Unobserved updates allocate no snapshots,
  watcher-only updates retain just the watched top-level values in a reused
  per-store table, so warmed watcher-only updates allocate nothing, and listener
  lists and watcher maps use immutable versions copied only when subscriptions
  change, including safely from inside a notification. In
  the included macOS arm64 Lua 5.4 microbenchmark, updates to a 2,000-field
  store were about 800x faster without observers and 110x faster with one
  watcher, while the required full-state snapshot kept the whole-store
  subscriber case near parity. These figures are platform- and
  workload-specific; `make profile-store` compares another revision locally.
  Because `update` now chooses its snapshot before the mutator runs, a
  subscriber or watcher added from inside a mutator is first notified by the
  next `set` or `update` rather than by the update that added it.
- The bundled ECS runtime iterates queries and systems without redundant
  per-entity liveness checks, wrapper closures, or temporary argument tables.
  Common query widths use specialized allocation-free loops, while wider
  queries reuse one argument buffer per iteration. In the included benchmark
  on macOS arm64 with LOVE 11.5.0 and LuaJIT 2.1, every measured workload ran
  at least 2.5× faster. The 10,000-entity four-component system improved about
  5.4× with JIT disabled and 20× with JIT forced on because it no longer
  creates roughly 2.3 MB of temporary tables per update. These figures are
  platform- and workload-specific. `make profile-ecs-love` compares against
  the latest release tag by default, or a selected `ECS_BASE_REF`.
- `Vec2` arithmetic whose operand types are known now emits as one
  constructor call instead of one BrineVector allocation per operator, with
  identical results including floating-point rounding. Fusion covers `+`, `-`,
  unary `-`, `*` by a number or `Vec2`, `/` by a nonzero number literal, and the
  matching compound assignments, when every repeated operand is a bare name,
  number expression, or `vec2(...)` call. Field and index reads such as
  `self.pos` and `positions[i]` are fused too when the expression is the whole
  right-hand side of an assignment, compound assignment, `local`, or `return`:
  each read is bound to a local exactly once, in evaluation order, inside a
  `do ... end` block. Comments inside the expression, deeper assignment
  targets, and anything else that may have observable evaluation keep
  BrineVector's operators. On macOS arm64 with LOVE 11.5.0 and the JIT
  disabled, `positions[i] = positions[i] + velocities[i] * dt` over 10,000
  vectors ran about 2.6× faster with half the garbage,
  `body.pos += body.vel * dt` about 2.3× faster, and a projectile step with
  three operators about 3.8× faster. With the JIT enabled, LuaJIT already
  removes the temporary vectors, and timings were unchanged. Project builds
  also fuse vector values inferred from required modules even when the
  consuming file never spells `vec2` or `Vec2`. Generated locals can appear in
  runtime error messages, and all hoisted reads occur before component
  arithmetic, so later side-effecting `__index` reads may run before an earlier
  invalid operand raises. These figures are platform- and workload-specific.

### Fixed

- The combined Phase 2 inline-completion evaluator now measures the actual host
  query against an adopted immutable project corpus, including production
  validation and stale-version rejection, instead of substituting a parallel
  evaluator-only retrieval path.
- The deterministic inline-completion evaluator now samples pauses after
  internal whitespace, so its enabled whitespace context contributes to
  quality results, and it no longer credits whitespace-only snippet literals
  as saved characters.
- `tua check`, builds, and the language server no longer overflow the stack on
  an unannotated Lua function that reassigns a parameter from its own method
  call, such as `str = str:gsub(...)`. Name inference resolved the receiver
  through the assignment it belonged to without bound, so any project with the
  bundled `anim8.lua` in its source tree crashed. An assignment's value is now
  evaluated as of just before the assignment, as in Lua, so a reassigned Lua
  value such as `n = n + 1` also keeps its type instead of becoming unknown.
  Multi-assignments evaluate every right-hand value against the bindings from
  before the whole statement, preserving Lua's swap semantics.
- Typed calls nested inside a dynamic call's arguments are now checked. For
  example, `print(add(1))` reports `TL1004` when `add` requires two arguments,
  just as a statement-level `add(1)` does.
- Typing an unclosed parameter list, such as `local function f(` above
  existing code, no longer collapses the following lines during parsing. The
  default-value eraser replaced their newlines with spaces, which shifted
  diagnostic positions in release builds and failed an internal assertion in
  debug builds.
- Hover now preserves project-inferred types for locals copied from required
  module fields. For example, `local flow = Globals.flow` now shows the same
  derived `StateMachine` type used by completion instead of the fast
  current-file path prematurely reporting `any`.
- Declared sprite sheets and players are now assignable to the built-in
  `SpriteSheet` and `SpritePlayer` types. Nested clips such as
  `children = { hat = { sheet = Hat } }`, `local sheet: SpriteSheet = Hat`, and
  functions taking a `SpriteSheet` or `SpritePlayer` previously reported
  `TL1003: expected string, found string`, because the generic types required
  every name parameter to accept any string. Declared sheets still check their
  exact animation, marker, and child names.
- Audio voice handles and analysis jobs now type-check their own methods.
  `voice:fadeTo(...)`, `voice:stop()`, `job:status()`, and the other handle
  methods were typed as if called on the audio system and reported
  `self.off: required field is missing`. `audio:subscribe` callbacks also
  receive the documented `previous` control state as a second parameter.
- `if value then` and `if a and b then` now narrow nilable values in the
  guarded branch, as `if value ~= nil then` already did. Calling a method on a
  nilable value inside such a branch previously reported
  `TL1003: expected Counter, found nil`.
- Names followed by a comment on the same line, or preceded by a comment on
  the line above, now keep their types. Several analysis helpers read a token
  together with its surrounding comments, so `local sum = price + tax -- note`
  followed by `return sum` reported `TL1003: expected number, found nil`.
- A compound assignment after a comment line no longer copies that comment
  into its right-hand side (`x = -- comment` followed by `x + 1`).
- Compound assignments keep a binary right-hand side grouped: `x *= a + b` now
  emits `x = x * (a + b)` instead of `x = x * a + b`.
- Compound assignments on a type with an arithmetic metamethod now check the
  right-hand side against that operator, so `velocity *= 0.98` on a `Vec2` is
  accepted and keeps the `Vec2` type, while `velocity += 2` is still rejected.
- Unary minus on a `Vec2` now has type `Vec2`, using a new `__unm` metatable
  fact, instead of an unknown type.
- `Vec2` multiplication and division now reject operands other than a number or
  another `Vec2`, including `2 / velocity`, which BrineVector rejects at
  runtime. Plain `{ x, y }` tables no longer satisfy the built-in nominal
  `Vec2`; a project that declares its own `type Vec2` keeps it structural.
- Arithmetic metamethod operands are checked positionally, as Lua calls them:
  when the right operand supplies the metamethod, the left operand is checked
  against its first parameter.
- ECS query mutation now remains deterministic when `world:clear()` is called
  from a callback, and `world:add` rejects `nil` component values before they
  can corrupt component-store counts.
- ECS diagnostics now understand multiline calls, components exported from
  other modules, and inferred or annotated component-value variables. Typed
  pooled payloads no longer receive false missing-field or unknown-component
  errors, while incompatible values still report `TL5002`.
- Hover reference and implementation actions, including reference CodeLens
  clicks, now normalize VS Code and protocol-shaped locations before opening
  the references view, avoiding extension-host argument constraint failures.
- Editing a Lua module now compares its dependency surface using Lua source
  semantics, so implementation-only changes keep unchanged importers cached.
- Static ECS component schemas now flow through `world:get`, `world:add`, and
  `world:remove` across module exports, providing payload hover, completion,
  inlay hints, and field checking without repeated local annotations.
- Undefined-variable `TL4004` diagnostics are now errors in Tua sources, giving
  misspelled or undeclared names red editor and file decorations, while plain
  Lua sources retain warning severity for runtime-provided global compatibility.
- Required-module exports now preserve inferred built-in domain aliases such as
  `EcsEntityId`, `EcsWorld`, and `EcsComponent` in hover and inlay hints instead
  of degrading them to `any` or expanded structural types.
- Type-only imports referenced from anonymous function parameters and return
  annotations now resolve through project checking without leaving stale type
  mismatch diagnostics, while preserving imported table-field completion.
- Release checksum manifests now use portable LF line endings, and extension
  publishing tolerates older CRLF entries produced by Windows builders.

## [0.2.9] - 2026-10-16

### Added

- Opt-in `[[asset_pipelines]]` run standalone importers through a versioned
  manifest protocol, cache results by configuration and input content, surface
  source-linked diagnostics, materialize typed generated modules safely, and
  participate in `check`, `build`, and `watch`.
- Declaration-only `.d.tua` modules publish aliases with `export type` without
  producing Lua output. Namespace and named `import type` declarations plus
  named type re-exports support project diagnostics, navigation, type-context
  completion, cycle detection, and symbol-level cache invalidation.
- `--!tua generated` marks Lua 5.1-compatible generated `.tua` modules for
  direct parsing, while LuaDoc array contracts validate records incrementally
  without requiring a plain-Lua data module and handwritten typed facade.
- Static `spriteSheet({...})` configurations now derive exact animation and
  marker names, ordered multi-row frame ranges, registration origins, and a
  replaceable `SpritePlayer` runtime with named playback and manual seeking.
- Sprite animations can preserve per-frame trim/source metadata, and sheets
  can compose named child sheets through a declarative nested display tree.
- A compiler-aware `audioSystem({...})` helper provides typed buses, cues,
  effects, and layered music scenes; cached built-in audio analysis supplies
  envelopes and tempo metadata to generated catalogs and the VS Code Audio
  Explorer.
- `make release-version VERSION=<version>` now synchronizes release metadata,
  runs CI checks, creates the release commit, and adds an annotated local tag
  without pushing it.
- A provider-neutral, compiler-backed LLM language evaluation suite supplies 40
  executable tasks, compact prompt cards, reference and must-fail controls,
  JSONL model interchange, category reports, and an optional loopback-only
  Ollama lane. Trusted CI verifies the offline corpus without contacting a
  model.
- Representative LSP benchmarks now cover large single files, 100- and
  1,000-file projects, deep dependency chains, diamonds, and cycles. Separate
  large-table profiles measure compiler/LSP latency and peak memory.

### Changed

- The language server now derives project layout from the shared project model,
  routes requests to the active workspace in multi-root sessions, batches
  semantic warming, preserves runtime-module facade types across forwarding
  layers, and reserves request capacity so client follow-ups are not starved by
  background work.
- Restricted Mode launches the bundled server with explicitly contained
  execution and workspace behavior. Build outputs, generated assets, project
  loading, and external tool sessions now fail closed when paths escape their
  configured roots.
- Trusted CI and tagged release verification are separated from untrusted pull
  requests. Linux exercises the real LOVE debugger/runtime path, while macOS
  no longer bypasses Gatekeeper for an unsigned LOVE application bundle.
- The VS Code extension package is minimized, activates project UI only for Tua
  workspaces, and resolves bundled server binaries portably across supported
  platforms and checkout line endings.
- Performance trend collection now writes and uploads deterministic smoke/full
  reports, validates report freshness, and uses bounded shared-runner budgets
  for representative completion workloads.

### Fixed

- Large generated table modules now use lexical grammar selection instead of
  speculative parsing and panic recovery, class discovery uses indexed source
  positions, and inferred structural unions use hash-bucketed stable
  deduplication instead of repeated deep comparisons.
- Sprite previews now honor static nonuniform duration tables, and API/MCP
  asset metadata refreshes the workspace asset index before answering.
- Repeated version synchronization now preserves Cargo lockfile package
  boundaries before the release helper performs its verification pass.
- Restricted execution no longer permits unsafe server selection or filesystem
  traversal through build outputs, generated assets, configuration, API/MCP
  paths, or project discovery.
- Anonymous functions and named functions now enforce non-`nil` return paths
  consistently, while runtime module facades keep projected exports precise
  instead of forwarding an entire dynamic module surface.
- Compound assignments now reject unsupported computed/call targets and lower
  accepted name and field-chain targets structurally with single-evaluation
  semantics.
- Deep require graphs, type-only re-export chains, and dependency cycles use
  stack-safe traversal and retain precise editor behavior at representative
  project sizes.
- Polling file watching now bounds debounce batches and synchronizes readiness,
  preventing missed external asset-pipeline changes and Windows shutdown
  timeouts.
- LSP fixtures no longer scan the shared temporary directory, depend on host
  line endings, or assume Unix executable names, keeping local and hosted tests
  deterministic across Linux, macOS, and Windows.
- Parser, generated-table, and analysis paths now apply bounded depth, input,
  process, stderr, and memory-sensitive behavior; dependency and release
  automation were hardened alongside the documented security model.

## [0.2.8] - 2026-07-31

### Changed

- Extension registry publishing now starts only after the GitHub release
  workflow completes successfully, while retaining manual tag-based recovery.
- Version bumps now use `make set-version VERSION=<version>` to update the Rust
  workspace, Cargo lockfile, and VS Code package metadata together.

### Fixed

- Debug-server Make targets now select the platform executable suffix, so LSP
  smoke, profiling, ranking, and debugger commands invoke `tua.exe` on Windows.

## [0.2.7] - 2026-07-31

### Fixed

- LSP test fixtures now normalize module paths and derive declaration paths
  from file URIs, keeping completion and hover assertions portable on Windows.

## [0.2.6] - 2026-07-30

### Changed

- The VS Code extension is now published as `SolenodonteLabs.tua` on Visual
  Studio Marketplace and under the `SolenodonteLabs` Open VSX namespace.

## [0.2.5] - 2026-07-30

### Fixed

- Windows release tests now use the same analysis-thread stack size as the Tua
  CLI and language server, preventing debug AST walks from overflowing the
  smaller default Windows test-thread stack.
- File URI conversion now preserves valid separators and drive prefixes on
  Windows, handles UNC paths, and keeps virtual `tua:/` document identities
  stable across platforms.
- The embedded default `tua.toml` template now retains LF line endings on
  Windows checkouts, keeping generated configuration and schema drift checks
  deterministic.
- The mixed Tua/Lua LOVE showcase is included in release checkouts so its
  compiler and runtime integration test can run on every platform.
- The two-sample representative benchmark smoke gate now allows shared-runner
  variance without relaxing stale-result or semantic-validation failures.

## [0.2.0] - 2026-07-30

### Added

- An experimental compiler-backed **Tua: Preview State Machine** graph with
  initial-state emphasis, multi-source and wildcard routes, cycles, live edit
  refresh, multiple-machine selection, distinct theme-aware pastel state
  colors, obstacle-aware routing corridors, and source navigation without
  executing project code. Hover actions now link directly to state-machine,
  sprite-sheet, and recognized asset previews through explicitly trusted
  commands.
- Experimental, opt-in local Ollama inline completions with compiler-built FIM
  context, a Lua-first Tua/LOVE feature harness, inferred-local guidance,
  foreign-syntax rejection, stale-safe insertion-aware cloned-analysis
  validation, loopback-only transport, warming/status commands, cancellation,
  caching, and source-free counters.
- Read-only `tua api --stdio` JSON-RPC and `tua mcp --stdio` external-tool
  sessions, including model context/validation, explicit refresh and overlays,
  edit previews, a compact `llms.txt` contract, and twelve MCP tools.
- Suppressible class-design lints for child constructors that skip `super(...)`
  on a returning path (`TL4057`), overridable method calls during open-class
  initialization (`TL4058`), and redundant type-only inherited fields
  (`TL4059`). Always-on class contract failures remain `TL1008`.
- Resolved `---@deprecated` API guidance through standard lint `TL4056`,
  module exports, hover, completion tags, and deprecated semantic tokens.
- Standard lint rules for `tua lint` and the default-on
  `diagnostics.rules` editor/check setting, including symbol, declaration,
  control-flow, format-string, table-operation, and expression guidance.
- Source-mapped LOVE debugging through **Tua: Debug LOVE Project**. Builds now
  emit standard `*.lua.map` sidecars alongside Tua traceback maps, allowing the
  Second Local Lua Debugger extension to bind `.tua` breakpoints and show
  mapped Tua stack frames while debugging generated Lua. Game workspaces can
  start the same prepared workflow from `.vscode/launch.json` with
  `tuaProject: true`.
- A zero-setup Baton-backed `input({...})` helper with derived control and pair
  names, LOVE input-source completion and validation, name-dependent return
  signatures, active-device typing, and an on-demand bundled `baton.lua`
  runtime.
- An explicit zero-setup `store({...})` helper with inferred state reads,
  typed replacement and mutation, whole-store and keyed subscriptions,
  idempotent unsubscribe functions, and an on-demand `tuastore.lua` runtime.
- A zero-setup `stateMachine({...})` helper backed by lua-state-machine, with
  derived state/event unions, generated event methods, callback and value
  completion, and an on-demand bundled `tuastatemachine.lua` runtime.
- A zero-setup `ecs` module with a bundled data-oriented `tuaecs.lua` runtime,
  documented completion, hover, named signatures, world queries, and systems.
- A zero-setup `objectPool({...})` helper with item-aware typing, lifecycle
  completion and hover, prewarming, guarded release, cleanup hooks, and an
  on-demand bundled `tuaobjectpool.lua` runtime.
- A VS Code quick-pick and editor-toolbar command for Full, Compact, Types
  Only, Parameters Only, and Off inlay-hint modes. Compact restores the exact
  previous Tua-specific hint-length preference when another mode is selected.
- A compiler-backed `Explain Type / Why Is This Any?` command with source-linked
  annotation, inference, widening, narrowing, module, field, and dynamic
  fallback steps.
- Generated LOVE callback assistance with `TL5006` typo/signature diagnostics,
  typo rename fixes, and a source action for missing core lifecycle callbacks.
- Compiler-owned asset inventory and a VS Code Tua Assets Explorer grouped by
  type and static usage, with reference navigation, dimensions, refresh,
  reveal, and LSP-aware file rename.
- Asset path casing warning `TL2008` and conservative unused-asset hint
  `TL2009`; dynamic asset loading remains supported.
- A compiler-backed VS Code module dependency explorer for static `require` and
  `import` relationships, unresolved resolutions, cycles, reverse dependencies,
  exported surfaces, and source-linked "Why Is This Module Included?" paths.
- A compiler-backed VS Code ECS Explorer for project components, systems,
  queries, conservative callback read/write access, exact source navigation,
  and non-diagnostic allocation insights.
- A compiler-backed VS Code Object Pool Explorer for pool declarations,
  lifecycle operations, item types, conservative unreleased-acquire warnings,
  and source navigation, plus a quick fix for repeated zero-argument
  constructors.
- Conservative refactor assists for extracting selected expressions to locals
  or parameterized local functions, and inlining stable local bindings across
  resolved reads.
- A quick fix that generates a named Tua table type from stable local table
  literals and annotates the local binding in the same workspace edit.
- Exact-code quick fixes that suppress an eligible diagnostic for its line or
  file while preserving existing comments and respecting suppression settings;
  suppression actions are excluded from safe fix-all.
- SignalBus graph filters for event, bus, file, listener, and emitter views,
  plus direct schema-conflict display and actions to create typed listeners or
  declarations from compiler metadata.
- Shared VS Code webview, URI/range, error, and document-response utilities now
  own CSP nonces, safe JSON embedding, HTML escaping, location opening, and
  stale-response checks across editor domains.

### Changed

- Example profiling now measures intentional lint-diagnostic exits instead of
  aborting before JSON reports are written. CI workflows also use Node
  24-compatible GitHub action releases for checkout, setup, and artifacts. The
  reduced-sample representative completion smoke gate now allows 2.5 seconds
  for shared-runner contention while retaining its stale-result and response
  validation checks. Full performance-trend runs use a separate 30-second
  shared-runner ceiling, and their freshness check now uses a validated
  new-version completion as its protocol-ordering barrier.
- Model completion now distinguishes short local edits from function-body
  completion. Function contexts may generate and validate complete bodies up to
  64 lines instead of sharing the former five-line limit.
- Language-server request workers now use an explicit parser-safe stack budget,
  so large files remain responsive while functions and nested Lua blocks are
  temporarily incomplete during editing.
- Expected inline-completion cancellations and content-modified responses are
  now quiet. The extension also distinguishes Tua language-server failures from
  missing Ollama servers, models, and timeouts in its completion status.
- **Tua: Open Generated Lua Beside Tua** now saves the active source, rebuilds
  its project with the selected Tua executable, and reloads an already-open
  generated editor before showing the emitted Lua.
- Standalone `super(...)` calls remain constructor calls when preceded by
  comments; punctuation inside comment trivia no longer makes lowering treat
  them as member access.
- Native `T[]` array syntax now parses consistently in aliases, locals,
  parameters, returns, class fields, and class methods. The Luau-only `{ T }`
  array shorthand remains rejected with guidance to use Tua syntax. Indexed
  writes are checked against the array element contract, and assignment hover
  keeps the target index and value types distinct.
- A post-parse Tua dialect validator now rejects Luau-only grammar as blocking
  `TL0004` before semantic analysis or emission, with targeted remediation for
  constructs such as `::` type assertions and `continue`. Successful emission
  still includes a final Lua 5.1 parse, with `TL2010` reserved for compiler
  output that violates the target-language invariant.
- `TL1003` now reports structured nested field, dictionary, tuple, callback
  parameter, and callback-return mismatch paths. Table-literal failures
  highlight the offending leaf value, while root mismatches retain concise
  declared type names.
- Hover now resolves nested built-in helper fields and callback parameters.
  Definition opens virtual schemas for fixed configuration fields and follows
  source-derived store keys, sprite animation names, state-machine events, and
  callback names back to their originating entries.
- Record-shaped tables with compatible named string fields now satisfy
  string-keyed dictionary types, including static `spriteSheet` animation maps.
- Class names, fields, and methods now support source-accurate definition,
  references, and project-wide rename, including nominal instances exported
  through static modules. Resolved named table-shape fields are also renameable.
- Class inheritance now preserves field contracts: redeclarations must keep the
  resolved parent type, and non-`nil` fields must be initialized on every
  constructor path through an assignment, default, or guaranteed parent
  initializer.
- Static module exports now preserve nominal class identity and inheritance, so
  structurally identical classes remain distinct across `require` and `import`
  boundaries.
- Classes may now extend a parent declared later in the file. Lowering keeps a
  stable forward parent table, so inherited methods and `super` calls work once
  the parent declaration has executed.
- Class constructors now forward typed varargs and preserve every explicit
  `super(...)` argument, while member calls such as `helper.super()` remain
  ordinary Lua calls. Subclasses may declare constructor signatures independent
  of their parents; each `super(...)` call is still checked against the parent
  initializer.
- Optimized class constructors now preserve explicit constructor semantics by
  applying each class's `init` assignments before its field defaults.
- Class parsing now preserves class-like text in Lua long-bracket strings and
  comments, reports `TL1008` for unrecognized members, and accepts table-shaped
  method return types. Checker diagnostics produced from generated class bodies
  now map back to the original class declaration instead of generated Lua lines.
- Exact-code `tua-ignore-line`, `tua-ignore-next-line`, and header-only
  `tua-ignore-file` suppressions are now enabled by default. Empty directives
  and broad category suppressions report `TL4025`, while Luau `--!nolint`
  guidance points to Tua's file form.
- `MisleadingAndOr` now identifies the exact `false` or `nil` alternative,
  points at the complete expression, and recommends a LuaJIT-safe `if`
  statement assignment instead of Luau-only conditional-expression syntax.
- `ComparisonPrecedence` now exempts symmetric negation, reports the actual
  operators with inverse-equality or explicit-`and` guidance, and highlights
  the complete ambiguous expression.
- `DuplicateCondition` now structurally compares expressions, flattens grouped
  boolean chains, preserves runtime literal identity, suppresses the common Lua
  and-or ternary idiom, and points diagnostics at the repeated condition with
  its origin.
- `TableOperations` now resolves Lua builtins, detects expanding final
  `table.insert` calls, and uses shared table types for conservative `#` and
  `ipairs` guidance, including `__len` and `__ipairs` support.
- Native standalone dictionary annotations such as `{ [string]: Value }` now
  lower to dictionary types instead of losing their index signature.
- `DuplicateLocal` now reports repeated local and parameter names uniformly as
  `TL4043`, recognizes implicit method `self`, identifies the original
  declaration, and accepts repeated `_` placeholders.
- `ImportUnused` now recognizes dynamic calls to the global `require`, excludes
  lexically shadowed calls, counts qualified type references, includes `_`
  guidance, and backs import source actions with the same resolved usage facts.
- `FunctionUnused` now reports direct local and user-global function
  declarations as `TL4055`, with safe editor removal for complete declarations.
- Standard lint rules are enabled by default for `tua check` and editor
  diagnostics. Set `diagnostics.rules = false` to opt out; `tua lint` continues
  to enable the standard set for its own run.
- `UnknownGlobal` now recognizes explicit global assignments and simple global
  function declarations anywhere in the current Tua file, regardless of source
  order.
- Formatting and linting are now independent toolchain modules: `tua fmt` and
  `fmt --check` own canonical layout, while `tua lint` reports syntax/lint
  categories and `tua check` owns the complete semantic diagnostic pipeline.
- ECS analysis is enabled by default and can still be disabled through
  `[ecs].enabled` or the matching editor setting.
- VS Code syntax highlighting now covers the full Lua/Tua and game-helper
  surface, while semantic highlighting uses standard theme-compatible symbol
  types and declaration, readonly, deprecated, modification, and library
  modifiers.
- The VS Code extension now requires VS Code 1.94 or newer for native compact
  inlay-hint presentation.

### Migration

- Replace empty or category-wide inline ignores with explicit `TLxxxx` codes.
  Projects that forbid source suppressions can set
  `[diagnostics].inline_ignores = false`.
- Replace `TL4008` suppressions or filters with `TL4043`; the
  `duplicate_parameters` setting remains available and now emits `TL4043`.
- Projects that need the previous lint-free `tua check` and editor behavior can
  set `[diagnostics].rules = false`.
- Remove `diagnostics.formatting_lints` and the
  `tua.diagnostics.formattingLints` editor override. Use `tua fmt --check` for
  formatting enforcement and `diagnostics.rules` for the standard lint rules.

## [0.1.0] - 2026-07-16

### Added

- Typed Lua parsing, checking, readable Lua 5.1/LuaJIT emission, source maps,
  formatting, linting, watch builds, and project-aware module analysis.
- A preemptible language server with completion, hover, signature help,
  navigation, refactors, semantic tokens, inlay hints, diagnostics, and LOVE
  catalog intelligence.
- LOVE asset helpers, generated LOVE 11.x API data, Vec2, SignalBus, ECS, and
  preview-gated anim8-backed sprite-sheet support.
- Platform-specific VSIX packages containing matching Tua server binaries and
  standalone server archives with SHA-256 checksums.

### Compatibility

- Tua 0.1 targets Lua 5.1-style Lua, LuaJIT, and LOVE 11.x.
- The CLI, language server, Rust crates, and VS Code extension now share version
  `0.1.0` from the Rust workspace metadata.

### Migration

- Replace any development VSIX named `tua-0.0.1.vsix` with the VSIX matching
  your operating system and architecture.
- Project source and `tua.toml` files require no migration for this coordinated
  release.

[Unreleased]: https://github.com/Kyonru/tua/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/Kyonru/tua/compare/v0.12.0...v1.0.0
[1.0.0-alpha]: https://github.com/Kyonru/tua/compare/v0.12.0...af0e3a8189e441804079afe7ff5052e25b5e7ce7
[0.12.0]: https://github.com/Kyonru/tua/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/Kyonru/tua/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/Kyonru/tua/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/Kyonru/tua/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/Kyonru/tua/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/Kyonru/tua/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/Kyonru/tua/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/Kyonru/tua/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/Kyonru/tua/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/Kyonru/tua/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/Kyonru/tua/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/Kyonru/tua/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/Kyonru/tua/compare/v0.2.9...v0.3.0
[0.2.9]: https://github.com/Kyonru/tua/compare/v0.2.8...v0.2.9
[0.2.8]: https://github.com/Kyonru/tua/compare/v0.2.7...v0.2.8
[0.2.7]: https://github.com/Kyonru/tua/compare/v0.2.6...v0.2.7
[0.2.6]: https://github.com/Kyonru/tua/compare/v0.2.5...v0.2.6
[0.2.5]: https://github.com/Kyonru/tua/compare/v0.2.0...v0.2.5
[0.2.0]: https://github.com/Kyonru/tua/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Kyonru/tua/releases/tag/v0.1.0
