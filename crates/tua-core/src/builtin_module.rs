//! Built-in runtime modules typed from shared runtime contracts.
//!
//! `Tween` and `Camera` are globals in Tua source, like `ECS`: using one emits
//! `local Tween = require("tuatween")`, and `tua build` copies the runtime.
//! Most contracts come from runtime LuaDoc; Dialogue and BoundedQueue reuse the
//! same typed declarations as their explicit imports.

use std::cell::Cell;
use std::path::Path;
use std::sync::OnceLock;

use std::collections::BTreeSet;

use full_moon::ast;
use full_moon::visitors::Visitor;

use crate::types::{build_type_environment, Type, TypeEnvironment};
use crate::ParsedSource;

pub(crate) struct BuiltinModule {
    /// The global name used in Tua source.
    pub name: &'static str,
    /// The `require` name of the bundled runtime.
    pub runtime: &'static str,
    pub source: &'static str,
    pub summary: &'static str,
    pub documentation: &'static str,
}

impl BuiltinModule {
    /// Source-dependent contracts must stay out of the shared default catalog.
    pub(crate) fn is_lazy(&self) -> bool {
        matches!(
            self.name,
            "Log" | "AudioDesign" | "Dialogue" | "BoundedQueue" | "PGM" | "Shove"
        )
    }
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

#[cfg(feature = "luau-migration-spike")]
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
    documentation: "Load and hot reload named shaders with `ShaderScan.new()`, `scanner:load_shader(name, path)`, and `scanner:update(dt)`. Use `scanner:preload(entries, on_progress?, on_complete?)` for one compile per update and `ShaderScan.safe_send` for optional uniforms.",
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
    documentation: "Write filterable messages with `Log.info(...)`, `Log.warn(...)`, or `Log.error(...)`; use `Log.scope(\"combat\")` to name a subsystem. Debug and trace messages require `Log.setLevel`.",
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

// These modules are inferred together and shared by the common type environment.
// Opt-in APIs below are inferred only for files that mention them.
pub(crate) const EAGER_MODULES: &[BuiltinModule] =
    &[TWEEN, CAMERA, SHADER_SCAN, ROT, BEHAVIOR_TREE, SCENE3D];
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
    SHOVE,
    PGM,
];

pub(crate) const TWEEN_INSTANCE_TYPE: &str = "tween.Tween";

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

struct ModuleContract {
    value: Type,
    aliases: Vec<(String, Type)>,
}

impl Default for ModuleContract {
    fn default() -> Self {
        Self {
            value: Type::Any,
            aliases: Vec::new(),
        }
    }
}

pub(crate) fn module(name: &str) -> Option<&'static BuiltinModule> {
    MODULES.iter().find(|module| module.name == name)
}

/// The module's export type, inferred once from its LuaDoc with the runtime's
/// own classes inlined, so no internal type names leak into user code.
pub(crate) fn matches_module_type(candidate: &Type, module: &BuiltinModule) -> bool {
    !INFERRING.with(Cell::get) && candidate == &module_type(module)
}

pub(crate) fn module_type(module: &BuiltinModule) -> Type {
    if module.name == DIALOGUE.name {
        return crate::dialogue::module_type();
    }
    if module.name == BOUNDED_QUEUE.name {
        return crate::bounded_queue::module_type();
    }
    if module.name == TWEEN_PREFERRED.name {
        return module_type(&TWEEN);
    }
    static LOG_TYPE: OnceLock<Type> = OnceLock::new();
    static AUDIO_TYPE: OnceLock<Type> = OnceLock::new();
    static SHOVE_TYPE: OnceLock<Type> = OnceLock::new();
    static PGM_TYPE: OnceLock<Type> = OnceLock::new();
    let lazy = match module.name {
        "Log" => Some((&LOG_TYPE, &LOG)),
        "AudioDesign" => Some((&AUDIO_TYPE, &AUDIO_DESIGN)),
        "Shove" => Some((&SHOVE_TYPE, &SHOVE)),
        "PGM" => Some((&PGM_TYPE, &PGM)),
        _ => None,
    };
    if let Some((cache, builtin)) = lazy {
        return cache
            .get_or_init(|| {
                std::thread::Builder::new()
                    .name(format!("tua-{}-type", builtin.name))
                    .stack_size(16 * 1024 * 1024)
                    .spawn(move || {
                        INFERRING.with(|inferring| inferring.set(true));
                        infer_module_contract(builtin).value
                    })
                    .ok()
                    .and_then(|thread| thread.join().ok())
                    .unwrap_or(Type::Any)
            })
            .clone();
    }
    let index = EAGER_MODULES
        .iter()
        .position(|candidate| candidate.name == module.name)
        .expect("module comes from MODULES");
    eager_module_contracts()[index].value.clone()
}

fn eager_module_contracts() -> &'static [ModuleContract] {
    static CONTRACTS: OnceLock<Vec<ModuleContract>> = OnceLock::new();
    CONTRACTS.get_or_init(|| {
        // Inference recurses deeply over a whole module. Run it once on a
        // thread with a known stack, whichever thread asks first.
        std::thread::Builder::new()
            .name("tua-builtin-modules".to_owned())
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                // The runtimes' own environments must not include the modules
                // being inferred, or inference would wait on itself.
                INFERRING.with(|inferring| inferring.set(true));
                EAGER_MODULES.iter().map(infer_module_contract).collect()
            })
            .and_then(|thread| {
                thread
                    .join()
                    .map_err(|_| std::io::Error::other("built-in module inference panicked"))
            })
            .unwrap_or_else(|_| {
                EAGER_MODULES
                    .iter()
                    .map(|_| ModuleContract::default())
                    .collect()
            })
    })
}

fn infer_module_contract(module: &BuiltinModule) -> ModuleContract {
    let path = Path::new(module.runtime).with_extension("lua");
    let Ok(parsed) = crate::parse_lua_source(&path, module.source.to_owned()) else {
        return ModuleContract::default();
    };
    let Ok(environment) = build_type_environment(&parsed) else {
        return ModuleContract::default();
    };
    let value = crate::module_index::infer_module_exports_with_optional_environment(
        &parsed,
        Some(&environment),
    )
    .map(|exports| inline_aliases(&exports.value_type, &environment, &mut Vec::new()))
    .unwrap_or(Type::Any);
    let mut aliases = Vec::new();
    if module.name == SCENE3D.name {
        for name in [
            "SceneCapsuleContact",
            "SceneCharacter",
            "SceneMeshAsset",
            "SceneMeshPose",
            "SceneMeshVertex",
            "ScenePoint",
            "SceneWorld",
        ] {
            if environment.alias(name).is_some() {
                let ty = inline_aliases(&Type::alias(name), &environment, &mut Vec::new());
                aliases.push((name.to_owned(), ty));
            }
        }
    }
    ModuleContract { value, aliases }
}

/// Replace aliases defined by the runtime with their structure. A class that
/// refers to itself becomes `any` at the back-edge, as it does across module
/// boundaries in a project.
fn inline_aliases(ty: &Type, environment: &TypeEnvironment, visiting: &mut Vec<String>) -> Type {
    match ty {
        Type::Readonly(inner) => Type::readonly(inline_aliases(inner, environment, visiting)),
        Type::Alias(name) => {
            // LOVE's Source is a platform type, not a helper-local class.
            // Expanding its recursive method graph makes this module's public
            // signature enormous and can overflow while formatting it.
            if name == "Source" {
                return ty.clone();
            }
            if visiting.contains(name) {
                if name == "Tween" {
                    return Type::alias(TWEEN_INSTANCE_TYPE);
                }
                return Type::Any;
            }
            let Some(definition) = environment.alias(name) else {
                return ty.clone();
            };
            visiting.push(name.clone());
            let mut inlined = inline_aliases(definition, environment, visiting);
            if name == "RotRng" {
                if let Type::Table(table) = &mut inlined {
                    // LuaDoc method binders are deliberately unsupported. These
                    // methods are assigned ordinary generic free functions by
                    // the runtime; use those annotations as the shared contract.
                    for (method, implementation) in
                        [("choice", "rngChoice"), ("shuffle", "rngShuffle")]
                    {
                        if let Some(contract) = environment
                            .function(implementation)
                            .and_then(|function| function.as_type())
                        {
                            table.insert(
                                method,
                                crate::types::TableField::required(inline_aliases(
                                    &contract,
                                    environment,
                                    visiting,
                                )),
                            );
                        }
                    }
                }
            }
            visiting.pop();
            if name == "Tween" {
                if let Type::Table(table) = &mut inlined {
                    table.mark_nominal("builtin:tween.Tween", "Tween", std::iter::empty());
                }
            }
            inlined
        }
        Type::Union(types) => Type::union(
            types
                .iter()
                .map(|ty| inline_aliases(ty, environment, visiting)),
        ),
        Type::Function(function) => {
            let mut function = function.clone();
            for parameter in &mut function.parameters {
                if parameter.documentation.is_none() {
                    if let Type::Alias(name) = &parameter.ty {
                        parameter.documentation =
                            environment.alias_documentation(name).map(str::to_owned);
                    }
                }
                parameter.ty = inline_aliases(&parameter.ty, environment, visiting);
            }
            if let Some(vararg) = function.vararg_type.as_mut() {
                **vararg = inline_aliases(vararg, environment, visiting);
            }
            *function.return_type = inline_aliases(&function.return_type, environment, visiting);
            for return_type in &mut function.return_types {
                *return_type = inline_aliases(return_type, environment, visiting);
            }
            for overload in &mut function.overloads {
                if let Type::Function(inlined) =
                    inline_aliases(&Type::Function(overload.clone()), environment, visiting)
                {
                    *overload = inlined;
                }
            }
            Type::Function(function)
        }
        Type::Table(table) => {
            let mut inlined = table.clone();
            let fields = table
                .fields()
                .map(|(name, field)| (name.to_owned(), field.clone()))
                .collect::<Vec<_>>();
            for (name, mut field) in fields {
                field.ty = inline_aliases(&field.ty, environment, visiting);
                inlined.insert(name, field);
            }
            Type::Table(inlined)
        }
        Type::Array(item) => Type::array(inline_aliases(item, environment, visiting)),
        Type::Tuple(items) => Type::tuple(
            items
                .iter()
                .map(|item| inline_aliases(item, environment, visiting)),
        ),
        Type::Dictionary { key, value } => Type::dictionary(
            inline_aliases(key, environment, visiting),
            inline_aliases(value, environment, visiting),
        ),
        Type::Primitive(_)
        | Type::Any
        | Type::StringLiteral(_)
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => ty.clone(),
    }
}

thread_local! {
    static INFERRING: Cell<bool> = const { Cell::new(false) };
}

/// The public tween instance contract is finite: its fluent return edges use
/// a namespaced alias instead of dropping to `any` when the LuaDoc recurses.
pub(crate) fn builtin_type_aliases() -> Vec<(String, Type)> {
    if INFERRING.with(Cell::get) {
        return Vec::new();
    }
    static TWEEN_INSTANCE: OnceLock<Type> = OnceLock::new();
    let instance = TWEEN_INSTANCE.get_or_init(|| {
        let Type::Table(module) = module_type(&TWEEN) else {
            return Type::Any;
        };
        let Some(to) = module.field("to") else {
            return Type::Any;
        };
        let Type::Function(to) = &to.ty else {
            return Type::Any;
        };
        match *to.return_type.clone() {
            Type::Table(mut table) => {
                table.mark_nominal("builtin:tween.Tween", "Tween", std::iter::empty());
                Type::Table(table)
            }
            other => other,
        }
    });
    let mut aliases = vec![(TWEEN_INSTANCE_TYPE.to_owned(), instance.clone())];
    aliases.extend(
        eager_module_contracts()
            .iter()
            .flat_map(|contract| contract.aliases.iter().cloned()),
    );
    aliases
}

/// Locals that make the built-in modules visible in `parsed`. A module whose
/// name the file declares anywhere, as a local, parameter, function, or
/// global assignment, is left out so the project's own value wins.
pub(crate) fn builtin_locals(
    parsed: &ParsedSource,
    declared: &BTreeSet<String>,
) -> Vec<(String, Type)> {
    if INFERRING.with(Cell::get) {
        return Vec::new();
    }
    MODULES
        .iter()
        .filter(|module| !module.is_lazy() || parsed.source.contains(module.name))
        .filter(|module| !declared.contains(module.name))
        .map(|module| (module.name.to_owned(), module_type(module)))
        .collect()
}

/// Whether `name` refers to the built-in module in `parsed`.
pub(crate) fn is_visible(parsed: &ParsedSource, name: &str) -> bool {
    module(name).is_some() && !declared_names(parsed).contains(name)
}

pub(crate) fn declared_names(parsed: &ParsedSource) -> BTreeSet<String> {
    #[derive(Default)]
    struct Declarations(BTreeSet<String>);

    impl Visitor for Declarations {
        fn visit_local_assignment(&mut self, local: &ast::LocalAssignment) {
            self.0
                .extend(local.names().iter().map(|name| name.token().to_string()));
        }

        fn visit_local_function(&mut self, function: &ast::LocalFunction) {
            self.0.insert(function.name().token().to_string());
        }

        fn visit_function_declaration(&mut self, function: &ast::FunctionDeclaration) {
            let name = function.name();
            if name.names().len() == 1 && name.method_name().is_none() {
                if let Some(name) = name.names().iter().next() {
                    self.0.insert(name.token().to_string());
                }
            }
        }

        fn visit_function_body(&mut self, body: &ast::FunctionBody) {
            for parameter in body.parameters() {
                if let ast::Parameter::Name(name) = parameter {
                    self.0.insert(name.token().to_string());
                }
            }
        }

        fn visit_assignment(&mut self, assignment: &ast::Assignment) {
            for variable in assignment.variables() {
                if let ast::Var::Name(name) = variable {
                    self.0.insert(name.token().to_string());
                }
            }
        }
    }

    let mut declarations = Declarations::default();
    declarations.visit_ast(&parsed.ast);
    declarations.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tween_after_checks_each_overload_as_a_complete_contract() {
        let prelude = "local box = {x=0}\nlocal t = tween.to(box, 1, {x=1})\n";
        for call in ["t:after(.5, {x=2})", "t:after(box, .5, {x=2})"] {
            crate::check_tua_source("src/main.tua", format!("{prelude}{call}\n"))
                .expect("valid after overload");
        }
        for call in [
            "t:after(\"slow\", {x=2})",
            "t:after(box, \"slow\", {x=2})",
            "t:after(.5, 2)",
            "tween.to(box, 1, {x=1}):after(\"slow\", {x=2})",
        ] {
            let errors = crate::check_tua_source("src/main.tua", format!("{prelude}{call}\n"))
                .expect_err("bad overload must reject");
            assert!(
                errors
                    .iter()
                    .any(|error| error.code == Some(crate::DiagnosticCode::TYPE_MISMATCH)),
                "{call}: {errors:?}"
            );
        }
        let source = format!("{prelude}t:after(.5, {{x=2}})\n");
        let help = crate::signature_help_tua_source(
            "src/main.tua",
            &source,
            crate::SourcePosition { line: 3, column: 9 },
        )
        .unwrap()
        .unwrap();
        assert_eq!(help.signatures.len(), 2, "{help:?}");
    }

    #[test]
    fn tween_fluent_setters_keep_their_type_across_chains() {
        let source = "local t = tween.to({ x = 0 }, 1, { x = 1 }):ease(\"linear\"):delay(0.1)\nt:oncomplete(function() end)\n";
        let diagnostics = crate::check_tua_source("src/main.tua", source)
            .err()
            .unwrap_or_default();
        assert!(
            diagnostics
                .iter()
                .all(|error| error.code != Some(crate::DiagnosticCode::TYPE_MISMATCH)),
            "{diagnostics:?}"
        );
        for call in [
            "tween.to({x=0}, 1, {x=1}):ease(\"linear\"):delay(\"slow\")",
            "tween.to({x=0}, 1, {x=1}):ease(\"linear\"):delay(0.1):ease(\"bounce\")",
        ] {
            let errors = crate::check_tua_source("src/main.tua", call)
                .expect_err("invalid later setter must be checked");
            assert!(
                errors
                    .iter()
                    .any(|error| error.code == Some(crate::DiagnosticCode::TYPE_MISMATCH)),
                "{call}: {errors:?}"
            );
        }
        let completions = crate::complete_tua_source(
            "src/main.tua",
            "local t = tween.to({x=0}, 1, {x=1}):ease(\"linear\")\nt:",
            crate::SourcePosition { line: 2, column: 3 },
        )
        .expect("completion");
        assert!(
            completions.iter().any(|item| item.label == "delay"),
            "{completions:?}"
        );
        let shadowed_type = "type Tween = number\nlocal t = tween.to({x=0}, 1, {x=1}):ease(\"linear\")\nt:delay(0.1)\n";
        let diagnostics = crate::check_tua_source("src/main.tua", shadowed_type)
            .err()
            .unwrap_or_default();
        assert!(
            diagnostics
                .iter()
                .all(|error| error.code != Some(crate::DiagnosticCode::TYPE_MISMATCH)),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn camera_coordinate_methods_type_every_return_value() {
        let source = "local cam = Camera.new()\nlocal x, y = cam:toWorld(10, 20)\nlocal left, top, width, height = cam:visibleBounds()\nlocal good: number = y\nlocal alsoGood: number = height\nprint(x, left, top, width, good, alsoGood)\n";
        let diagnostics = crate::check_tua_source("src/main.tua", source)
            .err()
            .unwrap_or_default();
        assert!(
            diagnostics
                .iter()
                .all(|error| error.code != Some(crate::DiagnosticCode::TYPE_MISMATCH)),
            "{diagnostics:?}"
        );
        let bad =
            "local cam = Camera.new()\nlocal x, y = cam:toWorld(10, 20)\nlocal bad: string = y\n";
        let errors = crate::check_tua_source("src/main.tua", bad)
            .expect_err("the second coordinate must be checked");
        assert!(
            errors
                .iter()
                .any(|error| error.code == Some(crate::DiagnosticCode::TYPE_MISMATCH)),
            "{errors:?}"
        );
        let hover = crate::hover_tua_source(
            "src/main.tua",
            "local cam = Camera.new()\nlocal x, y = cam:toWorld(10, 20)\nprint(y)\n",
            crate::SourcePosition { line: 3, column: 7 },
        )
        .expect("hover")
        .expect("second coordinate hover");
        assert!(hover.contents.contains("number"), "{hover:?}");
    }

    #[test]
    fn module_types_are_structural_and_carry_their_contracts() {
        assert!(
            EAGER_MODULES
                .iter()
                .enumerate()
                .all(|(index, module)| { MODULES[index].name == module.name }),
            "shared built-in type cache must follow the eager module prefix"
        );
        let parsed = crate::parse_lua_source(Path::new("tuarot.lua"), ROT.source.to_owned())
            .expect("the Rot runtime parses as Lua");
        crate::types::build_type_environment(&parsed)
            .unwrap_or_else(|errors| panic!("Rot runtime types fail to build: {errors:#?}"));
        for module in MODULES {
            let ty = module_type(module);
            let Type::Table(_) = &ty else {
                panic!("{} should export a table, found {ty}", module.name);
            };
            let rendered = ty.to_string();
            for internal in [
                "Tween",
                "TweenGroup",
                "Camera",
                "CameraOptions",
                "CameraRect",
            ] {
                if module.runtime == TWEEN.runtime && internal == "Tween" {
                    continue;
                }
                assert!(
                    !rendered.contains(&format!(": {internal}"))
                        && !rendered.contains(&format!("-> {internal}")),
                    "{}: {rendered}",
                    module.name
                );
            }
        }

        let tween = module_type(module("tween").expect("tween"));
        assert_eq!(tween, module_type(module("Tween").expect("Tween")));
        let tween_instance = builtin_type_aliases();
        assert!(matches!(tween, Type::Table(_)));
        let Type::Table(instance) = &tween_instance[0].1 else {
            panic!("tween instance must be a table")
        };
        let easing = &instance.field("ease").expect("ease method").ty;
        assert!(easing.to_string().contains("\"quadout\""), "{easing}");
        let camera = module_type(module("Camera").expect("Camera"));
        assert!(camera.to_string().contains("\"platformer\""), "{camera}");
        let rot = module_type(module("Rot").expect("Rot"));
        assert!(rot.to_string().contains("\"sidewinder\""), "{rot}");
        assert!(rot.to_string().contains("astar"), "{rot}");
    }

    #[test]
    fn audio_design_global_is_typed_and_emitted_only_when_used() {
        let good = r#"local hit: Source = AudioDesign.render({ waveform = "noise", duration = 0.18, seed = 7 })
return hit
"#;
        crate::check_tua_source("src/main.tua", good).expect("typed procedural Source");
        let bad = "AudioDesign.render(\"laser\")\n";
        let errors = crate::check_tua_source("src/main.tua", bad)
            .expect_err("unsupported waveform must be rejected");
        assert!(
            errors
                .iter()
                .any(|error| error.code == Some(crate::DiagnosticCode::TYPE_MISMATCH)),
            "{errors:?}"
        );
        let bad_waveform = good.replace("\"noise\"", "\"laser\"");
        let errors = crate::check_tua_source("src/main.tua", bad_waveform)
            .expect_err("nested waveform literal must be checked");
        assert!(
            errors
                .iter()
                .any(|error| error.code == Some(crate::DiagnosticCode::TYPE_MISMATCH)),
            "{errors:?}"
        );
        let emitted = crate::emit_tua_source("src/main.tua", good).expect("emit");
        assert!(
            emitted.contains("require(\"tua.audio.design\")"),
            "{emitted}"
        );
        assert!(!crate::emit_tua_source("src/empty.tua", "return 1\n")
            .expect("emit")
            .contains("tua.audio.design"));
        let shadowed = crate::emit_tua_source(
            "src/shadowed.tua",
            "local AudioDesign = { render = function() return 1 end }\nreturn AudioDesign.render()\n",
        )
        .expect("emit local override");
        assert!(!shadowed.contains("tua.audio.design"), "{shadowed}");
    }

    #[test]
    fn log_global_is_typed_and_emitted_only_when_used() {
        let source = "Log.setLevel(\"debug\")\nLog.scope(\"combat\").warn(\"low health\", 2)\n";
        crate::check_tua_source("src/main.tua", source).expect("typed logging API");
        for invalid in ["Log.setLevel(\"verbose\")\n", "Log.scope(42)\n"] {
            assert!(
                crate::check_tua_source("src/main.tua", invalid).is_err(),
                "{invalid}"
            );
        }
        let completions = crate::complete_tua_source(
            "src/main.tua",
            "local combat = Log.scope(\"combat\")\ncombat.",
            crate::SourcePosition { line: 2, column: 8 },
        )
        .expect("scoped logger completion");
        assert!(
            completions.iter().any(|item| item.label == "warn"),
            "{completions:?}"
        );
        let emitted = crate::emit_tua_source("src/main.tua", source).expect("emit logging");
        assert!(
            emitted.contains("local Log = require(\"tualog\")"),
            "{emitted}"
        );
        let unused = crate::emit_tua_source("src/main.tua", "print(1)\n").expect("emit");
        assert!(!unused.contains("tualog"), "{unused}");
        let shadowed =
            crate::emit_tua_source("src/main.tua", "local Log = {}\nreturn Log\n").expect("emit");
        assert!(!shadowed.contains("tualog"), "{shadowed}");
    }

    #[test]
    fn log_file_configuration_has_typed_options() {
        let good = "Log.configure({console = false, file = {path = \"logs/game.log\", bufferBytes = 4096}})\nLog.flush()\nLog.close()\n";
        crate::check_tua_source("src/main.tua", good).expect("typed log file options");
        let bad = "Log.configure({file = {path = 42}})\n";
        assert!(crate::check_tua_source("src/main.tua", bad).is_err());
    }

    #[test]
    fn log_screen_configuration_and_draw_are_typed() {
        let good = "Log.configure({console = false, screen = {lines = 6, maxBytes = 256}})\nLog.draw(10, 20)\nLog.clearScreen()\n";
        crate::check_tua_source("src/main.tua", good).expect("typed log screen options");
        for bad in [
            "Log.configure({screen = {lines = \"many\"}})\n",
            "Log.configure({screen = {maxBytes = \"wide\"}})\n",
        ] {
            assert!(
                crate::check_tua_source("src/main.tua", bad).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn using_a_module_emits_its_require_once() {
        let emitted = crate::emit_tua_source(
            "src/main.tua",
            "local box = { x = 0 }\ntween.to(box, 1, { x = 1 })\ntween.update(0.1)\nlocal cam = Camera.new()\n",
        )
        .expect("emit");

        assert_eq!(
            emitted.matches("require(\"tuatween\")").count(),
            1,
            "{emitted}"
        );
        assert_eq!(
            emitted.matches("require(\"tuacamera\")").count(),
            1,
            "{emitted}"
        );
        assert!(
            emitted.starts_with("local tween = require(\"tuatween\")\n"),
            "{emitted}"
        );
    }

    #[test]
    fn a_project_binding_or_member_access_is_not_the_builtin() {
        let emitted = crate::emit_tua_source(
            "src/main.tua",
            "local tween = { to = function() end }\ntween.to()\nlocal ui = { Camera = { new = function() end } }\nui.Camera.new()\n",
        )
        .expect("emit");

        assert!(!emitted.contains("require("), "{emitted}");
        let checked = crate::check_tua_source(
            "src/main.tua",
            "local tween = { to = function(n: number): number return n end }\nlocal value: number = tween.to(1)\nprint(value)\n",
        );
        assert!(checked.is_ok(), "{checked:?}");
    }

    #[test]
    fn module_calls_are_checked_against_the_runtime_annotations() {
        let diagnostics = crate::check_tua_source(
            "src/main.tua",
            r#"local cam = Camera.new({ style = "orbit", zoom = 2 })
cam:shake("hard")
tween.to({ x = 0 }, 1, { x = "far" })
tween.update(0.016)
"#,
        )
        .expect_err("misuse should be reported");
        let messages = diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.line, diagnostic.message.clone()))
            .collect::<Vec<_>>();

        assert!(
            messages
                .iter()
                .any(|(line, message)| *line == 1 && message.contains("found \"orbit\"")),
            "{messages:#?}"
        );
        assert!(
            messages
                .iter()
                .any(|(line, message)| *line == 2 && message.contains("trauma")),
            "{messages:#?}"
        );
        assert!(
            messages
                .iter()
                .any(|(line, message)| *line == 3 && message.contains("values.x")),
            "{messages:#?}"
        );
        assert!(
            !messages.iter().any(|(line, _)| *line == 4),
            "{messages:#?}"
        );
    }

    #[test]
    fn rot_module_checks_seeded_map_and_dice_contracts() {
        let diagnostics = crate::check_tua_source(
            "src/main.tua",
            "local rng = Rot.Rng.new(4)\nlocal grid = Rot.Map.generate(11, 9, \"digger\", rng)\nlocal roll = Rot.Dice.roll(\"d6\", \"not an rng\")\n",
        )
        .expect_err("unsupported map and RNG arguments should be diagnosed");
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic.line == 2),
            "{diagnostics:#?}"
        );
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic.line == 3),
            "{diagnostics:#?}"
        );
    }

    #[test]
    fn modules_have_hover_and_completion() {
        let hover = crate::hover_tua_source(
            "src/main.tua",
            "local cam = Camera.new()\nprint(cam)\n",
            crate::SourcePosition {
                line: 1,
                column: 14,
            },
        )
        .expect("hover")
        .expect("a hover for Camera");
        assert!(
            hover.contents.contains("(built-in module) Camera"),
            "{}",
            hover.contents
        );

        let completions = crate::complete_tua_source(
            "src/main.tua",
            "local cam = Camera.new()\ntw",
            crate::SourcePosition { line: 2, column: 3 },
        )
        .expect("completions");
        assert!(
            completions
                .iter()
                .any(|completion| completion.label == "tween"),
            "{:?}",
            completions
                .iter()
                .map(|completion| &completion.label)
                .collect::<Vec<_>>()
        );
    }
}

#[cfg(test)]
mod rng_collection_tests {
    #[test]
    fn rng_collections_reject_non_arrays_and_keep_boolean_payloads() {
        crate::check_tua_source("src/main.tua", "local rng = Rot.Rng.new(42)\nlocal values: boolean[] = { false }\nlocal _picked: boolean = rng:choice(values)\nlocal _shuffled: boolean[] = rng:shuffle(values)\n").unwrap();
        for method in ["choice", "shuffle"] {
            let source = format!("local rng = Rot.Rng.new(42)\nlocal _value = rng:{method}(12)\n");
            assert!(crate::check_tua_source("src/main.tua", &source).is_err());
        }
    }

    #[test]
    fn rng_collections_editor_queries_preserve_elements() {
        let source = "type Item = { id: string }\nlocal items: Item[] = { { id = \"rifle\" } }\nlocal rng = Rot.Rng.new(42)\nlocal chosen = rng:choice(items)\nprint(chosen.id)\n";
        let hover = crate::hover_tua_source(
            "src/main.tua",
            source,
            crate::SourcePosition {
                line: 5,
                column: 14,
            },
        )
        .unwrap()
        .unwrap();
        assert!(hover.contents.contains("string"), "{}", hover.contents);
        let completion = crate::complete_tua_source(
            "src/main.tua",
            source,
            crate::SourcePosition {
                line: 5,
                column: 14,
            },
        )
        .unwrap();
        assert!(
            completion.iter().any(|item| item.label == "id"),
            "{completion:?}"
        );
        let signatures = crate::signature_help_tua_source(
            "src/main.tua",
            source,
            crate::SourcePosition {
                line: 4,
                column: 32,
            },
        )
        .unwrap()
        .unwrap();
        assert!(
            signatures
                .signatures
                .iter()
                .any(|signature| signature.label.contains("Item")
                    || signature.label.contains("string")),
            "{signatures:?}"
        );
    }

    #[test]
    fn rng_collections_preserve_element_types() {
        for call in ["rng:choice(items)", "rng:shuffle(items)[1]"] {
            let prefix = "type Item = { id: string }\nlocal items: Item[] = { { id = \"rifle\" } }\nlocal rng = Rot.Rng.new(42)\n";
            let valid = format!("{prefix}local value = {call}\nlocal _id: string = value.id\n");
            crate::check_tua_source("src/main.tua", &valid).expect("element type survives");
            let invalid = format!("{prefix}local value = {call}\nlocal _id: number = value.id\n");
            let errors = crate::check_tua_source("src/main.tua", &invalid)
                .expect_err("wrong field type rejected");
            assert!(
                errors
                    .iter()
                    .any(|error| error.message.contains("expected number, found string")),
                "{errors:?}"
            );
        }
    }
}

#[cfg(test)]
mod shove_tests {
    use super::*;

    #[test]
    fn shove_viewport_contract_is_typed() {
        let Type::Table(module) = module_type(&SHOVE) else {
            panic!("Shove must expose a typed module");
        };
        let field = module.field("getViewportWidth").expect("width query");
        assert!(
            matches!(&field.ty, Type::Function(f) if *f.return_type == Type::number()),
            "{field:?}"
        );
    }
}
