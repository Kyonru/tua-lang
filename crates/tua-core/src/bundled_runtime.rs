use std::collections::BTreeSet;

use full_moon::tokenizer::TokenType;

use crate::module_link::lua_required_modules;

#[derive(Clone, Copy)]
pub struct BundledRuntime {
    pub module: &'static str,
    pub file_name: &'static str,
    pub source: fn() -> &'static str,
    pub dependencies: &'static [&'static str],
    pub explicit_import: bool,
}

pub const RUNTIMES: &[BundledRuntime] = &[
    BundledRuntime {
        module: "shove",
        file_name: "shove.lua",
        source: || include_str!("../../../vendor/runtime/shove/shove.lua"),
        dependencies: &["shove-profiler", "shove.LICENSE"],
        explicit_import: true,
    },
    BundledRuntime {
        module: "shove-profiler",
        file_name: "shove-profiler.lua",
        source: || include_str!("../../../vendor/runtime/shove/shove-profiler.lua"),
        dependencies: &["shove.LICENSE"],
        explicit_import: true,
    },
    BundledRuntime {
        module: "shove.LICENSE",
        file_name: "shove.LICENSE",
        source: || include_str!("../../../vendor/runtime/shove/LICENSE"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.history",
        file_name: "tuadialogue/history.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/history.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.conditions",
        file_name: "tuadialogue/conditions.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/conditions.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuasave_shape",
        file_name: "tuasave_shape.lua",
        source: || include_str!("../../../vendor/runtime/tuasave_shape.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.text",
        file_name: "tuadialogue/text.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/text.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.checkpoint",
        file_name: "tuadialogue/checkpoint.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/checkpoint.lua"),
        dependencies: &["tuasave_json"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.media",
        file_name: "tuadialogue/media.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/media.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.actions",
        file_name: "tuadialogue/actions.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/actions.lua"),
        dependencies: &["tuasave_shape"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue/unicode.LICENSE",
        file_name: "tuadialogue/unicode.LICENSE",
        source: || include_str!("../../../vendor/runtime/tuadialogue/unicode.LICENSE"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.unicode_data",
        file_name: "tuadialogue/unicode_data.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/unicode_data.lua"),
        dependencies: &["tuadialogue/unicode.LICENSE"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.graphemes",
        file_name: "tuadialogue/graphemes.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/graphemes.lua"),
        dependencies: &["tuadialogue.unicode_data"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.rich",
        file_name: "tuadialogue/rich.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/rich.lua"),
        dependencies: &["tuadialogue.graphemes", "tuadialogue.text"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.timing",
        file_name: "tuadialogue/timing.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/timing.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue.reveal",
        file_name: "tuadialogue/reveal.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue/reveal.lua"),
        dependencies: &["tuadialogue.graphemes", "tuadialogue.timing"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuadialogue",
        file_name: "tuadialogue.lua",
        source: || include_str!("../../../vendor/runtime/tuadialogue.lua"),
        dependencies: &[
            "tuadialogue.text",
            "tuasave_shape",
            "tuadialogue.conditions",
            "tuadialogue.actions",
            "tuadialogue.media",
            "tuadialogue.checkpoint",
            "tuadialogue.history",
            "tuadialogue.reveal",
            "tuadialogue.rich",
        ],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuaboundedqueue",
        file_name: "tuaboundedqueue.lua",
        source: || include_str!("../../../vendor/runtime/tuaboundedqueue.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuascope",
        file_name: "tuascope.lua",
        source: || include_str!("../../../vendor/runtime/tuascope.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuascreens",
        file_name: "tuascreens.lua",
        source: || include_str!("../../../vendor/runtime/tuascreens.lua"),
        dependencies: &["tuascope"],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuatimer",
        file_name: "tuatimer.lua",
        source: || include_str!("../../../vendor/runtime/tuatimer.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuafixedstep",
        file_name: "tuafixedstep.lua",
        source: || include_str!("../../../vendor/runtime/tuafixedstep.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuagridsearch",
        file_name: "tuagridsearch.lua",
        source: || include_str!("../../../vendor/runtime/tuagridsearch.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuamotion",
        file_name: "tuamotion.lua",
        source: || include_str!("../../../vendor/runtime/tuamotion.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuamotion_effects",
        file_name: "tuamotion_effects.lua",
        source: || include_str!("../../../vendor/runtime/tuamotion_effects.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuahex",
        file_name: "tuahex.lua",
        source: || include_str!("../../../vendor/runtime/tuahex.lua"),
        dependencies: &["tuagridsearch"],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuagrid",
        file_name: "tuagrid.lua",
        source: || include_str!("../../../vendor/runtime/tuagrid.lua"),
        dependencies: &["tuagridsearch"],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tualayout",
        file_name: "tualayout.lua",
        source: || include_str!("../../../vendor/runtime/tualayout.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuapriorityqueue",
        file_name: "tuapriorityqueue.lua",
        source: || include_str!("../../../vendor/runtime/tuapriorityqueue.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuamotion_shapes",
        file_name: "tuamotion_shapes.lua",
        source: || include_str!("../../../vendor/runtime/tuamotion_shapes.lua"),
        dependencies: &["tuaverlet", "tuafixedstep"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuaspring",
        file_name: "tuaspring.lua",
        source: || include_str!("../../../vendor/runtime/tuaspring.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuaik",
        file_name: "tuaik.lua",
        source: || include_str!("../../../vendor/runtime/tuaik.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuaverlet",
        file_name: "tuaverlet.lua",
        source: || include_str!("../../../vendor/runtime/tuaverlet.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuacollision",
        file_name: "tuacollision.lua",
        source: || include_str!("../../../vendor/runtime/tuacollision.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuaphysics",
        file_name: "tuaphysics.lua",
        source: || include_str!("../../../vendor/runtime/tuaphysics.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuaassets",
        file_name: "tuaassets.lua",
        source: || include_str!("../../../vendor/runtime/tuaassets.lua"),
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "brinevector",
        file_name: "brinevector.lua",
        source: crate::brinevector_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "anim8",
        file_name: "anim8.lua",
        source: crate::anim8_runtime_source,
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuasprite",
        file_name: "tuasprite.lua",
        source: crate::tuasprite_runtime_source,
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuaspritesheet",
        file_name: "tuaspritesheet.lua",
        source: || include_str!("../../../vendor/runtime/tuaspritesheet.lua"),
        dependencies: &["anim8", "tuasprite"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuasignal",
        file_name: "tuasignal.lua",
        source: crate::tuasignal_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuaecs",
        file_name: "tuaecs.lua",
        source: crate::tuaecs_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuaobjectpool",
        file_name: "tuaobjectpool.lua",
        source: crate::tuaobjectpool_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuastatemachine",
        file_name: "tuastatemachine.lua",
        source: crate::tuastatemachine_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuastore",
        file_name: "tuastore.lua",
        source: crate::tuastore_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuaaudio",
        file_name: "tuaaudio.lua",
        source: crate::tuaaudio_runtime_source,
        dependencies: &["tuasignal", "tuastore"],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuai18n",
        file_name: "tuai18n.lua",
        source: crate::tuai18n_runtime_source,
        dependencies: &[
            "tuadialogue.text",
            "smiti18n",
            "smiti18n.format",
            "smiti18n.plural",
            "smiti18n.interpolate",
            "smiti18n.variants",
            "smiti18n.version",
            "smiti18n.LICENSE",
        ],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuasave",
        file_name: "tuasave.lua",
        source: crate::tuasave_runtime_source,
        dependencies: &["tuasave_json", "tuasave_shape"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuasave_json",
        file_name: "tuasave_json.lua",
        source: crate::tuasave_json_runtime_source,
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "smiti18n",
        file_name: "smiti18n/init.lua",
        source: || include_str!("../../../vendor/runtime/smiti18n/init.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "smiti18n.format",
        file_name: "smiti18n/format.lua",
        source: || include_str!("../../../vendor/runtime/smiti18n/format.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "smiti18n.plural",
        file_name: "smiti18n/plural.lua",
        source: || include_str!("../../../vendor/runtime/smiti18n/plural.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "smiti18n.interpolate",
        file_name: "smiti18n/interpolate.lua",
        source: || include_str!("../../../vendor/runtime/smiti18n/interpolate.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "smiti18n.variants",
        file_name: "smiti18n/variants.lua",
        source: || include_str!("../../../vendor/runtime/smiti18n/variants.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "smiti18n.version",
        file_name: "smiti18n/version.lua",
        source: || include_str!("../../../vendor/runtime/smiti18n/version.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "smiti18n.LICENSE",
        file_name: "smiti18n/LICENSE",
        source: || include_str!("../../../vendor/runtime/smiti18n/LICENSE"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tua.audio.design",
        file_name: "tua/audio/design.lua",
        source: crate::tua_audio_design_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuatween",
        file_name: "tuatween.lua",
        source: crate::tuatween_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuapgm",
        file_name: "tuapgm.lua",
        source: || crate::builtin_module::PGM.source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuascene3d_daylight",
        file_name: "tuascene3d_daylight.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_daylight.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_foliage",
        file_name: "tuascene3d_foliage.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_foliage.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_field",
        file_name: "tuascene3d_field.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_field.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_particles",
        file_name: "tuascene3d_particles.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_particles.lua"),
        dependencies: &["tuascene3d_daylight"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_water",
        file_name: "tuascene3d_water.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_water.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_lens",
        file_name: "tuascene3d_lens.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_lens.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_paint",
        file_name: "tuascene3d_paint.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_paint.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_terrain_sweep",
        file_name: "tuascene3d_terrain_sweep.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_terrain_sweep.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_ramp_sweep",
        file_name: "tuascene3d_ramp_sweep.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_ramp_sweep.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_capsule",
        file_name: "tuascene3d_capsule.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_capsule.lua"),
        dependencies: &[],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_heightfield",
        file_name: "tuascene3d_heightfield.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_heightfield.lua"),
        dependencies: &["tuascene3d_terrain_sweep"],
        explicit_import: false,
    },
    BundledRuntime {
        module: "tuascene3d_animation",
        file_name: "tuascene3d_animation.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_animation.lua"),
        dependencies: &["tuascene3d_model"],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuascene3d_model",
        file_name: "tuascene3d_model.lua",
        source: || include_str!("../../../vendor/runtime/tuascene3d/tuascene3d_model.lua"),
        dependencies: &["tuascene3d"],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuascene3d",
        file_name: "tuascene3d.lua",
        source: || crate::builtin_module::SCENE3D.source,
        dependencies: &[
            "tuascene3d_heightfield",
            "tuascene3d_capsule",
            "tuascene3d_ramp_sweep",
            "tuascene3d_paint",
        ],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuacamera",
        file_name: "tuacamera.lua",
        source: crate::tuacamera_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuashaderscan",
        file_name: "tuashaderscan.lua",
        source: crate::tuashaderscan_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuarot",
        file_name: "tuarot.lua",
        source: crate::tuarot_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tuabehavior",
        file_name: "tuabehavior.lua",
        source: crate::tuabehavior_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "tualog",
        file_name: "tualog.lua",
        source: crate::tualog_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
    BundledRuntime {
        module: "baton",
        file_name: "baton.lua",
        source: crate::baton_runtime_source,
        dependencies: &[],
        explicit_import: true,
    },
];

pub fn bundled_runtime(module: &str) -> Option<&'static BundledRuntime> {
    RUNTIMES.iter().find(|runtime| runtime.module == module)
}

pub fn bundled_runtime_requirements(source: &str) -> BTreeSet<&'static str> {
    let mut required = lua_required_modules(source)
        .filter_map(|module| bundled_runtime(&module).map(|runtime| runtime.module))
        .collect::<BTreeSet<_>>();
    if required.contains("tuamotion") {
        collect_motion_modules(source, &mut required);
    }
    // A factory may be referenced through a local alias of Scene3D. Inspect its
    // literal member name; the build combines requirements across source files.
    if [
        "waterSurface",
        "foliageMaterial",
        "daylight",
        "addModel",
        "emit",
        "startEmitter",
        "addParticleField",
        "setResolution",
        "setTiltShift",
        "setDepthOfField",
    ]
    .iter()
    .any(|name| source.contains(name))
    {
        use full_moon::tokenizer::{Lexer, LexerResult};
        let tokens = Lexer::new(source, full_moon::LuaVersion::luau().with_luajit()).collect();
        if let LexerResult::Ok(tokens) | LexerResult::Recovered(tokens, _) = tokens {
            let tokens: Vec<_> = tokens
                .iter()
                .filter(|t| !t.token_type().is_trivia())
                .collect();
            if tokens.iter().any(|t| {
                matches!(t.token_type(),
                TokenType::StringLiteral { literal, .. } if literal.as_str() == "daylight")
            }) {
                required.insert("tuascene3d_daylight");
            }
            for pair in tokens.windows(2) {
                let name = match pair[1].token_type() {
                    TokenType::Identifier { identifier } if pair[0].to_string() == "." => {
                        identifier.as_str()
                    }
                    TokenType::StringLiteral { literal, .. } if pair[0].to_string() == "[" => {
                        literal.as_str()
                    }
                    TokenType::Identifier { identifier }
                        if pair[0].to_string() == ":"
                            && matches!(
                                identifier.as_str(),
                                "addModel"
                                    | "emit"
                                    | "startEmitter"
                                    | "addParticleField"
                                    | "setResolution"
                                    | "setTiltShift"
                                    | "setDepthOfField"
                            ) =>
                    {
                        identifier.as_str()
                    }
                    _ => continue,
                };
                match name {
                    "addModel" => {
                        required.insert("tuascene3d_daylight");
                    }
                    "addParticleField" => {
                        required.insert("tuascene3d_field");
                    }
                    "emit" | "startEmitter" => {
                        required.insert("tuascene3d_particles");
                    }
                    "waterSurface" => {
                        required.insert("tuascene3d_water");
                    }
                    "foliageMaterial" => {
                        required.insert("tuascene3d_foliage");
                    }
                    "setResolution" | "setTiltShift" | "setDepthOfField" => {
                        required.insert("tuascene3d_lens");
                    }
                    _ => {}
                }
            }
        }
    }
    let mut pending = required.iter().copied().collect::<Vec<_>>();

    while let Some(module) = pending.pop() {
        let Some(runtime) = bundled_runtime(module) else {
            continue;
        };
        for dependency in runtime.dependencies {
            if required.insert(dependency) {
                pending.push(dependency);
            }
        }
    }

    required
}

// Only static member reads can safely narrow the facade. Passing the module
// to a function, returning it, or using a dynamic key keeps every family.
fn collect_motion_modules(source: &str, required: &mut BTreeSet<&'static str>) {
    use full_moon::node::Node;
    use std::collections::HashMap;
    const ALL: [&str; 4] = [
        "tuaspring",
        "tuaverlet",
        "tuamotion_shapes",
        "tuamotion_effects",
    ];
    let Ok(parsed) = crate::parse_lua_source("motion.lua", source) else {
        required.extend(ALL);
        return;
    };
    // Follow lexical bindings, so keys, parameters and shadowing locals with
    // the same spelling cannot add dependencies or mask a real alias.
    let scope = crate::scope::stock_lua_scope_map(&parsed);
    let references: HashMap<_, _> = scope
        .references()
        .iter()
        .filter_map(|r| Some((r.span.start, r.resolution.symbol_id()?)))
        .collect();
    let declarations: HashMap<_, _> = scope
        .declarations()
        .iter()
        .map(|d| (d.name_span.start, d.id))
        .collect();
    // Full Moon can visit both delimiters before the enclosed expression.
    let mut tokens: Vec<_> = parsed.ast.tokens().map(|t| t.token()).collect();
    tokens.sort_unstable_by_key(|token| token.start_position().bytes());
    let position = |i: usize| crate::SourcePosition::from_full_moon(tokens[i].start_position());
    let text = |i: usize| tokens.get(i).map(|token| token.to_string());
    let literal = |i: usize| match tokens.get(i)?.token_type() {
        TokenType::StringLiteral { literal, .. } => Some(literal.as_str()),
        _ => None,
    };
    let mut aliases = BTreeSet::new();
    let mut imports = false;
    for (i, token) in tokens.iter().enumerate() {
        let TokenType::Identifier { identifier } = token.token_type() else {
            continue;
        };
        let name = identifier.as_str();
        let next = if references
            .get(&position(i))
            .is_some_and(|id| aliases.contains(id))
        {
            i + 1
        } else if name == "require" {
            let parens = text(i + 1).as_deref() == Some("(");
            let module = i + 1 + usize::from(parens);
            if literal(module) != Some("tuamotion") {
                continue;
            }
            imports = true;
            module + 1 + usize::from(parens)
        } else {
            continue;
        };
        let member = match text(next).as_deref() {
            Some(".") => text(next + 1),
            Some("[") if text(next + 2).as_deref() == Some("]") => {
                literal(next + 1).map(str::to_owned)
            }
            Some("[") => None,
            _ if i >= 3
                && text(i - 1).as_deref() == Some("=")
                && text(i - 3).as_deref() == Some("local") =>
            {
                if let Some(&id) = declarations.get(&position(i - 2)) {
                    aliases.insert(id);
                    continue;
                }
                None
            }
            _ => None,
        };
        match member.as_deref() {
            Some("spring" | "spring2" | "spring3") => {
                required.insert("tuaspring");
            }
            Some("constraints") => {
                required.insert("tuaverlet");
            }
            Some("rope" | "hair" | "tail" | "cloth") => {
                required.insert("tuamotion_shapes");
            }
            Some(
                "bob" | "sway" | "orbit" | "oscillate" | "bounce" | "shake" | "punch" | "recoil"
                | "squash" | "decay" | "damp" | "group" | "update" | "clear",
            ) => {
                required.insert("tuamotion_effects");
            }
            _ => {
                required.extend(ALL);
                return;
            }
        }
    }
    if !imports {
        required.extend(ALL);
    }
}

pub fn is_bundled_runtime_module(module: &str) -> bool {
    bundled_runtime(module).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirements_find_lua_imports_and_transitive_runtime_dependencies() {
        let required = bundled_runtime_requirements(
            r#"
local audio = require("tuaaudio")
local ignored = "require(\"brinevector\")"
-- require("tuaecs")
"#,
        );

        assert_eq!(
            required,
            BTreeSet::from(["tuaaudio", "tuasignal", "tuastore"])
        );
    }

    #[test]
    fn motion_selects_static_families_and_keeps_dynamic_access_safe() {
        let require = r#"local M = require("tuamotion")"#;
        let modules = |code: &str| bundled_runtime_requirements(&format!("{require}\n{code}"));
        assert_eq!(
            modules("local alias = M\nreturn alias.bob() -- M.spring"),
            BTreeSet::from(["tuamotion", "tuamotion_effects"])
        );
        assert_eq!(
            modules("return M['spring2']"),
            BTreeSet::from(["tuamotion", "tuaspring"])
        );
        assert_eq!(
            modules("return M.rope()"),
            BTreeSet::from(["tuamotion", "tuamotion_shapes", "tuaverlet", "tuafixedstep"])
        );
        for code in [
            "local require = M\nreturn require.bob()",
            "local obj = { M = 3 }\nreturn M.bob()",
            "local function f(M) return M.spring() end\nreturn M.bob()",
            "do local M = {} print(M.tail) end\nreturn M.bob()",
        ] {
            assert_eq!(
                modules(code),
                BTreeSet::from(["tuamotion", "tuamotion_effects"]),
                "{code}"
            );
        }
        for dynamic in ["return M", "call(M)", "local f = M[name]\nreturn f"] {
            let all = modules(dynamic);
            assert!(
                all.contains("tuamotion_effects")
                    && all.contains("tuaspring")
                    && all.contains("tuaverlet")
                    && all.contains("tuamotion_shapes")
            );
        }
    }

    #[test]
    fn water_is_selected_by_literal_member_access() {
        for source in [
            "local f = scene.waterSurface",
            "return scene['waterSurface']",
            "local f = scene. -- cached factory\nwaterSurface",
        ] {
            assert!(bundled_runtime_requirements(source).contains("tuascene3d_water"));
        }
        let dry = "local waterSurface = 'waterSurface' -- scene.waterSurface";
        assert!(!bundled_runtime_requirements(dry).contains("tuascene3d_water"));
    }

    #[test]
    fn lens_is_selected_by_camera_method_names() {
        for source in [
            "camera:setTiltShift({ blur = 0.01 })",
            "camera:setDepthOfField({ focus = 8 })",
            "camera:setResolution(270)",
            "local set = camera.setResolution",
        ] {
            assert!(bundled_runtime_requirements(source).contains("tuascene3d_lens"));
        }
        let dry = "local setTiltShift = 'setTiltShift' -- camera:setTiltShift()";
        assert!(!bundled_runtime_requirements(dry).contains("tuascene3d_lens"));
    }

    #[test]
    fn procedural_audio_runtime_is_included_only_when_imported() {
        assert!(bundled_runtime_requirements("return 1").is_empty());
        assert_eq!(
            bundled_runtime_requirements("local design = require('tua.audio.design')\n"),
            BTreeSet::from(["tua.audio.design"])
        );
    }
}
