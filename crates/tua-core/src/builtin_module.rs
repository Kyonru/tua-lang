//! Bundled module names, sources, and documentation.

use std::sync::OnceLock;

pub(crate) struct BuiltinModule {
    /// The global name used in Tua source.
    pub name: &'static str,
    /// The `require` name of the bundled runtime.
    pub runtime: &'static str,
    pub source: &'static str,
    pub summary: &'static str,
    pub documentation: &'static str,
}

pub(crate) const TWEEN: BuiltinModule = BuiltinModule {
    name: "tween",
    runtime: "tuatween",
    source: include_str!("../../../vendor/runtime/tuatween.lua"),
    summary: "built-in tweening module",
    documentation: "Tween numeric fields of any table with flux: \
        `tween.to(target, seconds, values)`, then call `tween.update(dt)` every frame.",
};

pub(crate) const TWEEN_PREFERRED: BuiltinModule = BuiltinModule {
    name: "Tween",
    runtime: TWEEN.runtime,
    source: TWEEN.source,
    summary: TWEEN.summary,
    documentation: "Animate numeric fields with `Tween.to(target, seconds, values)` and advance the default group with `Tween.update(dt)`.",
};

pub(crate) const CAMERA: BuiltinModule = BuiltinModule {
    name: "Camera",
    runtime: "tuacamera",
    source: include_str!("../../../vendor/runtime/tuacamera.lua"),
    summary: "built-in 2D camera module",
    documentation: "Create a 2D camera with `Camera.new({...})`: follow styles, \
        smoothing, bounds, zoom, shake, viewports, and screen/world conversion.",
};

pub(crate) const SHOVE: BuiltinModule = BuiltinModule {
    name: "Shove",
    runtime: "shove",
    source: include_str!("../../../vendor/runtime/shove/contract.lua"),
    summary: "fixed-resolution rendering and layer composition",
    documentation: "Set a virtual resolution with Shove.setResolution, then wrap drawing in Shove.beginDraw() and Shove.endDraw(). Use Shove.screenToViewport for picking.",
};

pub(crate) const PGM: BuiltinModule = BuiltinModule {
    name: "PGM",
    runtime: "tuapgm",
    source: include_str!("../../../vendor/runtime/tuapgm.lua"),
    summary: "portable graymap decoder",
    documentation: "Decode P2 or P5 bytes with PGM.decode(bytes). Read raw integer samples with raster:get(column, row) using zero-based coordinates.",
};

pub(crate) const SCENE3D: BuiltinModule = BuiltinModule {
    name: "Scene3D",
    runtime: "tuascene3d",
    source: include_str!("../../../vendor/runtime/tuascene3d/tuascene3d.lua"),
    summary: "experimental static 3D box world",
    documentation:
        "Create a world with `Scene3D.world()`. Place a box with `world:addBox({ center = ..., size = ... })`. Y points up, and size gives the full dimensions in world units. Pick a surface with `world:raycast(camera:screenRay(x, y), maxDistance)`. Enable `[scene3d]` in tua.toml to bundle the helper when used.",
};

pub(crate) fn scene3d_type_documentation(name: &str) -> Option<&'static str> {
    use crate::LuaDocAnnotationKind;
    use std::collections::BTreeMap;

    static DOCUMENTATION: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    DOCUMENTATION
        .get_or_init(|| {
            crate::parse_lua_doc_annotations("tuascene3d.lua", SCENE3D.source)
                .annotations
                .into_iter()
                .filter_map(|annotation| {
                    let name = match annotation.kind {
                        LuaDocAnnotationKind::Class(class) => class.name,
                        LuaDocAnnotationKind::Alias(alias) => alias.name,
                        _ => return None,
                    };
                    Some((name, annotation.documentation?))
                })
                .collect()
        })
        .get(name)
        .map(String::as_str)
}

pub(crate) const SHADER_SCAN: BuiltinModule = BuiltinModule {
    name: "ShaderScan",
    runtime: "tuashaderscan",
    source: include_str!("../../../vendor/runtime/tuashaderscan.lua"),
    summary: "shader iteration helpers",
    documentation: "Load and hot reload named shaders with `ShaderScan.new()`, `scanner:load_shader(name, path)`, and `scanner:update(dt)`. Use `scanner:preload(entries, on_progress?, on_complete?)` for one compile per update and `ShaderScan.safe_send` for optional uniforms. Pass `Log.scope(\"shaders\")` to `ShaderScan.new` for scoped diagnostics.",
};

pub(crate) const ROT: BuiltinModule = BuiltinModule {
    name: "Rot",
    runtime: "tuarot",
    source: include_str!("../../../vendor/runtime/tuarot.lua"),
    summary: "optional procedural game-generation toolkit",
    documentation: "Use seeded random streams, color helpers, dice, maze generation, grid pathfinding, field of view, simplex noise, grammar expansion, and radial lighting. The runtime is bundled only when `Rot` is referenced.",
};

pub(crate) const BEHAVIOR_TREE: BuiltinModule = BuiltinModule {
    name: "BehaviorTree",
    runtime: "tuabehavior",
    source: include_str!("../../../vendor/runtime/tuabehavior.lua"),
    summary: "opt-in behavior tree runtime",
    documentation: "Create a definition with `BehaviorTree.new(root)`, then call `tree:instance(context)` and `runner:update(dt)` from LOVE's update loop.",
};

pub(crate) const LOG: BuiltinModule = BuiltinModule {
    name: "Log",
    runtime: "tualog",
    source: include_str!("../../../vendor/runtime/tualog.lua"),
    summary: "opt-in game logging",
    documentation: "Write filterable messages with `Log.info(...)`, `Log.warn(...)`, or `Log.error(...)`; use `Log.scope(\"combat\")` to name a subsystem. Use `Log.setLevel` or `Log.setScopeLevel` to filter levels, and `Log.event(level, name, fields)` for structured events.",
};

pub(crate) const AUDIO_DESIGN: BuiltinModule = BuiltinModule {
    name: "AudioDesign",
    runtime: "tua.audio.design",
    source: include_str!("../../../vendor/runtime/tua/audio/design.lua"),
    summary: "procedural audio cue renderer",
    documentation: "Render a short, seeded waveform once to a reusable static LOVE Source.",
};

pub(crate) const DIALOGUE: BuiltinModule = BuiltinModule {
    name: "Dialogue",
    runtime: "tuadialogue",
    source: include_str!("../../../vendor/runtime/tuadialogue.lua"),
    summary: "renderer-independent dialogue playback",
    documentation: "Create an independent player with `Dialogue.new(document)`. The host owns rendering, input and timing; the runtime is included only when referenced.",
};

pub(crate) const BOUNDED_QUEUE: BuiltinModule = BuiltinModule {
    name: "BoundedQueue",
    runtime: "tuaboundedqueue",
    source: include_str!("../../../vendor/runtime/tuaboundedqueue.lua"),
    summary: "typed bounded FIFO",
    documentation: "Create a typed FIFO with `BoundedQueue.new(capacity, initial)`. Push rejects overflow without evicting existing items; pop releases retained references.",
};

pub(crate) const SCOPE: BuiltinModule = BuiltinModule {
    name: "Scope",
    runtime: "tuascope",
    source: include_str!("../../../vendor/runtime/tuascope.lua"),
    summary: "cleanup that runs once, last added first",
    documentation: "Create a cleanup owner with `Scope.new()`. Register cleanup functions with `scope:defer`, create owned scopes with `scope:child()`, build an instance with rollback using `scope:spawn(factory)`, share one lifetime with `scope:spawnBatch(placements, create, dispose)`, and run every cleanup once, last added first, with `scope:close()`. A failing cleanup does not stop the others; closing does not save.",
};

pub(crate) const SCREENS: BuiltinModule = BuiltinModule {
    name: "Screens",
    runtime: "tuascreens",
    source: include_str!("../../../vendor/runtime/tuascreens.lua"),
    summary: "independent screen stacks and visit lifecycle",
    documentation: "Create an independent screen stack with `Screens.new()`. Switch, push, pop, or reset typed screen tables, delegate update/draw, set screen.controls to an input player or list for automatic polling and event forwarding, and register visit cleanup with `visit:defer`.",
};

pub(crate) const TIMER: BuiltinModule = BuiltinModule {
    name: "Timer",
    runtime: "tuatimer",
    source: include_str!("../../../vendor/runtime/tuatimer.lua"),
    summary: "independent gameplay timer groups",
    documentation: "Create a timer group with `Timer.new()`. Schedule `after`, `every`, or `during` callbacks and advance the group with `timer:update(dt)`. Cancel individual handles or clear the group.",
};

pub(crate) const FIXED_STEP: BuiltinModule = BuiltinModule {
    name: "FixedStep",
    runtime: "tuafixedstep",
    source: include_str!("../../../vendor/runtime/tuafixedstep.lua"),
    summary: "bounded fixed-rate simulation and tick input",
    documentation: "Create a clock with `FixedStep.new(rate, options?)`. Call `simulation:update(dt, tick)`, queue input edges, and use `simulation:alpha()` between ticks. Pause, resume or reset an independent clock.",
};

pub(crate) const HEX: BuiltinModule = BuiltinModule {
    name: "Hex",
    runtime: "tuahex",
    source: include_str!("../../../vendor/runtime/tuahex.lua"),
    summary: "hexagonal grid coordinates, layouts and searches",
    documentation: "Cells are axial `q, r` numbers. Use `Hex.distance`, `Hex.neighbor`, `Hex.line`, `Hex.ring` and `Hex.range` on cells, and `Hex.key(q, r)` to store them in tables. `Hex.search()` finds movement ranges and cheapest routes over terrain costs. `Hex.layout({ size = 32 })` converts between cells, pixels and offset coordinates.",
};

pub(crate) const GRID: BuiltinModule = BuiltinModule {
    name: "Grid",
    runtime: "tuagrid",
    source: include_str!("../../../vendor/runtime/tuagrid.lua"),
    summary: "square grid cells and weighted searches",
    documentation: "Cells are integer `x, y` numbers. Use `Grid.distance`, `Grid.neighbor`, `Grid.direction` and `Grid.key(x, y)` on cells. `Grid.search({ diagonals = true })` finds movement ranges and cheapest routes over terrain costs, in four or eight directions.",
};

pub(crate) const LAYOUT: BuiltinModule = BuiltinModule {
    name: "Layout",
    runtime: "tualayout",
    source: include_str!("../../../vendor/runtime/tualayout.lua"),
    summary: "headless rectangles, rows, columns and stacks",
    documentation: "Use `Layout.rect(x, y, width, height)` in logical coordinates. Inset, align or split a rectangle, then draw with `:unpack()` and test points with `:contains(x, y)`. Arrange boxes with `Layout.row`, `Layout.column` or `Layout.stack` and read each node’s `bounds` after `root:arrange(viewport)`.",
};

pub(crate) const PRIORITY_QUEUE: BuiltinModule = BuiltinModule {
    name: "PriorityQueue",
    runtime: "tuapriorityqueue",
    source: include_str!("../../../vendor/runtime/tuapriorityqueue.lua"),
    summary: "typed priority queue",
    documentation: "Create a queue with `PriorityQueue.new()`. `queue:push(item, priority)` adds an item; `queue:pop()` removes the item with the lowest priority, and equal priorities leave in the order they were added.",
};

pub(crate) const MOTION: BuiltinModule = BuiltinModule {
    name: "Motion",
    runtime: "tuamotion",
    source: include_str!("../../../vendor/runtime/tuamotion.lua"),
    summary: "named motion effects, springs and secondary animation",
    documentation: "Use Motion.bob or Motion.shake for offsets, Motion.spring for a moving target and Motion.rope or Motion.cloth for secondary animation. Use Motion.constraints for custom graphs. IK and Tween work independently.",
};

pub(crate) const IK: BuiltinModule = BuiltinModule {
    name: "IK",
    runtime: "tuaik",
    source: include_str!("../../../vendor/runtime/tuaik.lua"),
    summary: "two-bone and chain inverse kinematics",
    documentation: "Create a planar limb with IK.twoBone or a FABRIK chain with IK.chain. Solve from a root to a target, then read joint and tip coordinates.",
};

pub(crate) const COLLISION: BuiltinModule = BuiltinModule {
    name: "Collision",
    runtime: "tuacollision",
    source: include_str!("../../../vendor/runtime/tuacollision.lua"),
    summary: "portable swept axis-aligned collision",
    documentation: "Create a collision world with `Collision.new({ layers = {...} })`. Add typed bounds and owners, filter pairs with groups and layer masks, and reuse query outputs. Use `world:movePlatform` before stepping a `world:character` controller.",
};

pub(crate) const PHYSICS: BuiltinModule = BuiltinModule {
    name: "Physics",
    runtime: "tuaphysics",
    source: include_str!("../../../vendor/runtime/tuaphysics.lua"),
    summary: "typed LÖVE rigid-body ownership and contact delivery",
    documentation: "Create a native physics world with `Physics.new({ layers = {...} })`. Register stock LÖVE fixtures with typed owners and named masks, then step the world and consume contact events after the native lock is released.",
};

pub(crate) const ASSETS: BuiltinModule = BuiltinModule {
    name: "Assets",
    runtime: "tuaassets",
    source: include_str!("../../../vendor/runtime/tuaassets.lua"),
    summary: "typed lazy game resources",
    documentation: "Open a resource directory with `Assets.new(\"assets\")`. Access typed nested assets lazily, acquire resources through cleanup scopes, and preload named groups on demand.",
};

// These modules are inferred together and shared by the common type environment.
// Opt-in APIs below are inferred only for files that mention them.
pub(crate) const MODULES: &[BuiltinModule] = &[
    TWEEN,
    CAMERA,
    SHADER_SCAN,
    ROT,
    BEHAVIOR_TREE,
    SCENE3D,
    TWEEN_PREFERRED,
    LOG,
    AUDIO_DESIGN,
    DIALOGUE,
    BOUNDED_QUEUE,
    SCOPE,
    SCREENS,
    TIMER,
    FIXED_STEP,
    HEX,
    GRID,
    LAYOUT,
    PRIORITY_QUEUE,
    MOTION,
    IK,
    COLLISION,
    PHYSICS,
    ASSETS,
    SHOVE,
    PGM,
];

pub(crate) fn preferred_names(
    ecs: bool,
    i18n: bool,
    save: bool,
) -> impl Iterator<Item = &'static str> {
    MODULES
        .iter()
        .filter(|module| module.name != TWEEN.name)
        .map(|module| module.name)
        .chain(
            [
                ecs.then_some(crate::ecs::PREFERRED_MODULE_NAME),
                i18n.then_some(crate::i18n::MODULE_NAME),
                save.then_some(crate::save::MODULE_NAME),
            ]
            .into_iter()
            .flatten(),
        )
}

/// Every global that Tua supplies without a `require`, whether or not the
/// project's configuration enables it. A project global of the same name wins.
pub(crate) fn helper_names() -> impl Iterator<Item = &'static str> {
    game_helper_names().chain(
        crate::asset::IMPLICIT_ASSET_LOADERS
            .iter()
            .map(|kind| kind.name()),
    )
}

/// The helpers that need a bundled runtime module.
pub(crate) fn game_helper_names() -> impl Iterator<Item = &'static str> {
    [
        crate::vector::CONSTRUCTOR_NAME,
        crate::signal::CONSTRUCTOR_NAME,
        crate::store::CONSTRUCTOR_NAME,
        crate::ecs::MODULE_NAME,
        crate::ecs::PREFERRED_MODULE_NAME,
        crate::object_pool::CONSTRUCTOR_NAME,
        crate::state_machine::CONSTRUCTOR_NAME,
        crate::input::CONSTRUCTOR_NAME,
        crate::audio::CONSTRUCTOR_NAME,
        crate::sprite::HELPER_NAME,
        crate::save::MODULE_NAME,
        crate::i18n::MODULE_NAME,
    ]
    .into_iter()
    .chain(MODULES.iter().map(|module| module.name))
}

pub(crate) fn module(name: &str) -> Option<&'static BuiltinModule> {
    MODULES.iter().find(|module| module.name == name)
}
