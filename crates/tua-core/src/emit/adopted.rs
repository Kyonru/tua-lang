//! Adopted Luau target lowering. All project/module/binding facts come from
//! the same owned upstream analysis result; this module never re-resolves
//! names or invokes the legacy type engine.
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use crate::analysis::luau_definitions::qualified_game_runtime;
use crate::analysis::luau_project::LuauProjectAnalysis;
use crate::analysis::luau_spike::{LuauQueryDetails, LuauSpan, LuauStatus};
use crate::source_text::byte_for_position;
use crate::{Diagnostic, DiagnosticCode, ProjectTarget, ProjectWorkspace, SourceSpan};

use super::luau::{
    apply_luau_plan_with_host_operations, extract_luau_operation_plan_with_fusions, LuauEmission,
    LuauEmissionPart, LuauLoweringOperation, LuauLoweringRequirement, LuauOperationKind,
    LuauOperationPlan, LuauPlanStatus, LuauRequirementKind, LuauStandardRuntimeHelper,
};

fn diagnostic(path: &Path, span: Option<SourceSpan>, message: impl Into<String>) -> Diagnostic {
    let span = span.unwrap_or(SourceSpan {
        start: crate::SourcePosition { line: 1, column: 1 },
        end: crate::SourcePosition { line: 1, column: 1 },
    });
    Diagnostic::error(path, span.start.line, span.start.column, message)
        .with_range(
            span.start.line,
            span.start.column,
            span.end.line,
            span.end.column,
        )
        .with_code(DiagnosticCode::EMIT_UNSUPPORTED_SYNTAX)
}

fn byte_range(source: &str, span: LuauSpan) -> Option<Range<usize>> {
    let span = span.to_source_span(source)?;
    Some(byte_for_position(source, span.start)?..byte_for_position(source, span.end)?)
}

fn quote_lua(value: &str) -> String {
    let mut output = String::from("\"");
    for byte in value.bytes() {
        use std::fmt::Write;
        match byte {
            b'"' => output.push_str("\\\""),
            b'\\' => output.push_str("\\\\"),
            32..=126 => output.push(char::from(byte)),
            _ => write!(output, "\\{byte:03}").expect("write to string"),
        }
    }
    output.push('"');
    output
}

/// The same qualification table drives generated native definitions,
/// explicit runtime interfaces and automatic host import injection.
fn helper_runtime(workspace: &ProjectWorkspace, name: &str) -> Option<&'static str> {
    qualified_game_runtime(workspace.config(), name)
}

fn known_game_helper(name: &str) -> bool {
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
    .contains(&name)
        || crate::builtin_module::MODULES
            .iter()
            .any(|module| module.name == name)
}

struct QualifiedLuauModule {
    plan: LuauOperationPlan,
    approved: Vec<LuauLoweringRequirement>,
    host: Vec<LuauLoweringOperation>,
}

fn apply_checked_luacats_annotations(
    path: &Path,
    source: &str,
    analysis: &LuauProjectAnalysis,
    plan: &mut LuauOperationPlan,
) {
    let Some(LuauQueryDetails::EmissionAnnotations {
        aliases,
        exports,
        return_span,
    }) = analysis
        .analysis
        .queries
        .iter()
        .filter_map(|query| query.details.as_ref())
        .find(|details| matches!(details, LuauQueryDetails::EmissionAnnotations { .. }))
    else {
        return;
    };
    let aliases = aliases
        .iter()
        .filter_map(|alias| {
            byte_range(source, alias.span).map(|range| (range.start, (range, alias)))
        })
        .collect::<BTreeMap<_, _>>();
    for operation in &mut plan.annotations {
        let Some((range, alias)) = aliases.get(&operation.range.start) else {
            continue;
        };
        if let [LuauEmissionPart::Generated {
            text,
            anchor: Some(anchor),
            ..
        }] = operation.segments.as_mut_slice()
        {
            if anchor == range && text.starts_with("-- Luau type alias:") {
                let indent = text.rsplit('\n').next().unwrap_or_default();
                *text = format!(
                    "---@alias {} {}\n{indent}",
                    alias.label.name, alias.label.type_label
                );
            }
        }
    }
    if !exports.is_empty() {
        if let Some(range) = return_span.and_then(|span| byte_range(source, span)) {
            use std::fmt::Write;
            let mut text = format!("---@class {}\n", super::luacats_export_class_name(path));
            for export in exports {
                writeln!(text, "---@field {} {}", export.name, export.type_label)
                    .expect("write to string");
            }
            plan.annotations.push(LuauLoweringOperation {
                kind: LuauOperationKind::LuacatsAnnotation,
                range: range.start..range.start,
                segments: vec![LuauEmissionPart::Generated {
                    text,
                    anchor: Some(range),
                    kind: LuauOperationKind::LuacatsAnnotation,
                }],
            });
        }
    }
}

/// Extract and qualify a plan for the exact checked source. Shared by the
/// emitter and static target diagnostics; neither asks a second type engine.
fn qualify_luau_target(
    path: &Path,
    source: &str,
    workspace: &ProjectWorkspace,
    analysis: &LuauProjectAnalysis,
    annotations: bool,
) -> Result<QualifiedLuauModule, Vec<Diagnostic>> {
    if analysis.analysis.entry != path || analysis.analysis.status != LuauStatus::Checked {
        return Err(vec![diagnostic(
            path,
            None,
            "No qualified upstream facts for this authored module",
        )]);
    }
    let project_global_writes = &analysis.analysis.project_global_writes;
    let reassigned = |binding: &str| {
        project_global_writes.contains("_G")
            || project_global_writes.contains(binding)
            || binding
                .split_once('.')
                .is_some_and(|(root, _)| project_global_writes.contains(root))
    };
    // Only the source graph's qualified stock BrineVector contract may
    // elide vector allocations or the actual host constructor invocation.
    // Known runtime-loader/global replacements keep ordinary Lua operators.
    let vector_fusions = (!reassigned("vec2")
        && !reassigned("require")
        && !reassigned("package.loaded")
        && !reassigned("package.preload"))
    .then_some(&analysis.analysis.vector_fusions);
    let mut plan = extract_luau_operation_plan_with_fusions(source, annotations, vector_fusions)
        .map_err(|error| vec![diagnostic(path, None, error.to_string())])?;
    if annotations {
        apply_checked_luacats_annotations(path, source, analysis, &mut plan);
    }
    // The syntax composer explicitly retains a factory prelude only when
    // at least one checked recipe survived. Do not infer this from text.
    let fused_factory = vector_fusions
        .filter(|_| {
            plan.operations.iter().any(|operation| {
                operation.kind == LuauOperationKind::RuntimePrelude
                    && operation.segments.iter().any(|segment| {
                        matches!(
                            segment,
                            LuauEmissionPart::Generated {
                                kind: LuauOperationKind::VectorFusion,
                                anchor: None,
                                ..
                            }
                        )
                    })
            })
        })
        .map(|facts| facts.constructor.as_str());
    let eliminated_vec2_use = |range: &Range<usize>| {
        let Some(index) = plan
            .operations
            .partition_point(|operation| operation.range.start <= range.start)
            .checked_sub(1)
        else {
            return false;
        };
        let operation = &plan.operations[index];
        operation.range.start <= range.start && range.end <= operation.range.end
            && operation.segments.iter().any(|segment| matches!(segment,
                LuauEmissionPart::Generated { kind: LuauOperationKind::VectorFusion, anchor: Some(_), .. }))
            && !operation.segments.iter().any(|segment| matches!(segment,
                LuauEmissionPart::SourceCopy(copy) if copy.start <= range.start && range.end <= copy.end))
    };
    if plan.status != LuauPlanStatus::Checked {
        let mut diagnostics = plan
            .diagnostics
            .iter()
            .map(|error| diagnostic(path, error.source_span, &error.message))
            .collect::<Vec<_>>();
        if diagnostics.is_empty() {
            diagnostics.push(diagnostic(
                path,
                None,
                plan.message
                    .as_deref()
                    .unwrap_or("Luau target plan rejected"),
            ));
        }
        return Err(diagnostics);
    }

    let target = ProjectTarget::parse(&workspace.config().target);
    let capabilities = target
        .luau_runtime_capabilities()
        .ok_or_else(|| vec![diagnostic(path, None, "Unqualified runtime target")])?;
    let mut approved = Vec::new();
    let mut errors = Vec::new();
    for requirement in &plan.requirements {
        let valid = match requirement.kind {
            LuauRequirementKind::GenericForIterator => {
                analysis.analysis.iterator_uses.iter().any(|fact| {
                    byte_range(source, fact.use_span).as_ref() == Some(&requirement.range)
                        && (fact.qualified
                            || (!fact.builtin.is_empty() && capabilities.has_global(&fact.builtin)))
                        && (fact.builtin.is_empty() || !reassigned(&fact.builtin))
                })
            }
            LuauRequirementKind::StandardRuntimeHelper => match requirement.helper {
                Some(LuauStandardRuntimeHelper::ToString) => {
                    capabilities.has_global("tostring") && !reassigned("tostring")
                }
                Some(LuauStandardRuntimeHelper::MathFloor) => {
                    capabilities.has_member("math", "floor") && !reassigned("math.floor")
                }
                None => false,
            },
        };
        if valid {
            approved.push(requirement.clone());
        } else {
            errors.push(diagnostic(path, Some(requirement.source_span), match requirement.kind {
                LuauRequirementKind::GenericForIterator => "Generalized iteration requires an explicit, qualified Lua iterator function or pairs/ipairs",
                LuauRequirementKind::StandardRuntimeHelper => "Lowering requires an unchanged stock standard runtime helper",
            }));
        }
    }

    let mut host = Vec::new();
    // The checked native Sprite constructor carries authored animation and
    // child order. Lua's hash iteration order cannot implement the first
    // animation/default and nested draw-order contracts. Compose source-owned
    // argument additions at the actual call tokens (including table-call
    // sugar); do not rewrite or reevaluate the user's config expression.
    for sprite in &analysis.analysis.sprite_constructions {
        let span = sprite.call_span.to_source_span(source);
        if !sprite.qualified {
            errors.push(diagnostic(
                path,
                span,
                sprite
                    .reason
                    .as_deref()
                    .unwrap_or("Sprite construction is not source-qualified"),
            ));
            continue;
        }
        let Some(call) = byte_range(source, sprite.call_span) else {
            errors.push(diagnostic(path, span, "Sprite call has no authored range"));
            continue;
        };
        let Some(argument) = byte_range(source, sprite.argument_span) else {
            errors.push(diagnostic(
                path,
                span,
                "Sprite argument has no authored range",
            ));
            continue;
        };
        let order = |keys: &[crate::analysis::luau_spike::LuauSpriteKey]| {
            format!(
                "{{{}}}",
                keys.iter()
                    .map(|key| quote_lua(&key.name))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let extra = format!(
            ", {}, {}",
            order(&sprite.animation_keys),
            order(&sprite.child_keys)
        );
        let Some(close) = call.end.checked_sub(1).map(|start| start..call.end) else {
            errors.push(diagnostic(path, span, "Sprite call has no closing token"));
            continue;
        };
        let kind = LuauOperationKind::DomainArgument;
        let generated = |text: String, anchor: Range<usize>| LuauEmissionPart::Generated {
            text,
            anchor: Some(anchor),
            kind,
        };
        if sprite.parenthesized && source.get(close.clone()) == Some(")") {
            host.push(LuauLoweringOperation {
                kind,
                range: close.clone(),
                segments: vec![
                    generated(extra, close.clone()),
                    LuauEmissionPart::SourceCopy(close),
                ],
            });
        } else if !sprite.parenthesized
            && argument.end == call.end
            && source.get(argument.start..argument.start + 1) == Some("{")
            && source.get(close.clone()) == Some("}")
        {
            let open = argument.start..argument.start + 1;
            host.push(LuauLoweringOperation {
                kind,
                range: open.clone(),
                segments: vec![
                    generated("(".to_owned(), open.clone()),
                    LuauEmissionPart::SourceCopy(open),
                ],
            });
            host.push(LuauLoweringOperation {
                kind,
                range: close.clone(),
                segments: vec![
                    LuauEmissionPart::SourceCopy(close.clone()),
                    generated(extra + ")", close),
                ],
            });
        } else {
            errors.push(diagnostic(
                path,
                span,
                "Sprite call tokens do not match checked source",
            ));
        }
    }
    // Preserve normal runtime requires, including a binding used only by a
    // type alias. Only a require inside erased type syntax has no effect.
    for require in analysis
        .requires
        .iter()
        .filter(|require| require.importer == path && !require.type_only)
    {
        if require.literal == require.module.canonical_runtime_key {
            continue;
        }
        if require.module.runtime_path.is_none() || reassigned("require") {
            errors.push(diagnostic(
                path,
                require.span.to_source_span(source),
                "Cannot qualify the canonical runtime require",
            ));
            continue;
        }
        let Some(range) = byte_range(source, require.span) else {
            errors.push(diagnostic(
                path,
                None,
                "Require literal has no authored source range",
            ));
            continue;
        };
        host.push(LuauLoweringOperation {
            kind: LuauOperationKind::CanonicalRequire,
            range: range.clone(),
            segments: vec![LuauEmissionPart::Generated {
                text: quote_lua(&require.module.canonical_runtime_key),
                anchor: Some(range),
                kind: LuauOperationKind::CanonicalRequire,
            }],
        });
    }

    // Exact helper reads come from actual upstream property identity.
    // Reuse the established stock Lua initializer, including the ordinary
    // project's replacement policy, and emit no unused helper.
    let mut math_helpers = BTreeMap::new();
    for usage in &analysis.analysis.math_helpers {
        let namespace = match usage.namespace.as_str() {
            "math" => crate::game_math::MathNamespace::Math,
            "love.math" if target.love_version.is_some() => {
                crate::game_math::MathNamespace::LoveMath
            }
            _ => {
                errors.push(diagnostic(
                    path,
                    usage.span.to_source_span(source),
                    "Game math namespace unavailable on target",
                ));
                continue;
            }
        };
        let Some(helper) = crate::game_math::qualified_helper(&usage.name) else {
            errors.push(diagnostic(
                path,
                usage.span.to_source_span(source),
                "Unqualified game math helper",
            ));
            continue;
        };
        let Some(range) = byte_range(source, usage.span) else {
            errors.push(diagnostic(
                path,
                None,
                "Game math helper has no authored range",
            ));
            continue;
        };
        if reassigned(if namespace == crate::game_math::MathNamespace::Math {
            "math"
        } else {
            "love.math"
        }) {
            errors.push(diagnostic(
                path,
                usage.span.to_source_span(source),
                "Cannot qualify game math namespace with a reassigned runtime binding",
            ));
            continue;
        }
        math_helpers
            .entry((namespace, helper.label))
            .or_insert((helper, range));
    }
    for ((namespace, _), (helper, range)) in math_helpers {
        host.push(LuauLoweringOperation {
            kind: LuauOperationKind::HostImport,
            range: 0..0,
            segments: vec![LuauEmissionPart::Generated {
                text: helper.definition(namespace),
                anchor: Some(range),
                kind: LuauOperationKind::HostImport,
            }],
        });
    }

    let mut asset_helpers = BTreeMap::new();
    for usage in analysis
        .analysis
        .global_uses
        .iter()
        .filter(|usage| !usage.type_only)
    {
        let Some(kind) = crate::asset::loader_kind(&usage.name) else {
            continue;
        };
        // A user-authored global replacement is not an implicit loader.
        // Upstream checks its normal function type; do not inject a wrapper.
        if reassigned(&usage.name) {
            continue;
        }
        if target.love_version.is_none() {
            errors.push(diagnostic(
                path,
                usage.use_span.to_source_span(source),
                format!("Asset helper {} requires a LÖVE target", usage.name),
            ));
            continue;
        }
        if let Some(range) = byte_range(source, usage.use_span) {
            asset_helpers.entry(kind).or_insert(range);
        } else {
            errors.push(diagnostic(path, None, "Asset helper has no authored range"));
        }
    }
    for (kind, range) in asset_helpers {
        use crate::asset::AssetLoaderKind;
        let params = kind.parameter_names().join(", ");
        let mut arguments = params.clone();
        match kind {
            AssetLoaderKind::Sound => arguments.push_str(", \"static\""),
            AssetLoaderKind::Music => arguments.push_str(", \"stream\""),
            _ => {}
        }
        // The local function is a first-class ordinary Lua value. Resolve
        // the LÖVE constructor when called (not at module load), preserving
        // mocked/updated host bindings, evaluation order and single results.
        host.push(LuauLoweringOperation {
            kind: LuauOperationKind::HostImport,
            range: 0..0,
            segments: vec![LuauEmissionPart::Generated {
                text: format!(
                    "local function {}({params})\n  return {}({arguments})\nend\n",
                    kind.name(),
                    kind.emitted_callee()
                ),
                anchor: Some(range),
                kind: LuauOperationKind::HostImport,
            }],
        });
    }

    let mut helpers = BTreeMap::new();
    for usage in analysis
        .analysis
        .global_uses
        .iter()
        .filter(|usage| !usage.type_only && known_game_helper(&usage.name))
    {
        let Some(runtime) = helper_runtime(workspace, &usage.name) else {
            errors.push(diagnostic(
                path,
                usage.use_span.to_source_span(source),
                if usage.name == crate::builtin_module::SCENE3D.name
                    && !workspace.config().scene3d.enabled
                {
                    "Game helper Scene3D is disabled; enable [scene3d] with enabled = true in tua.toml"
                        .to_owned()
                } else {
                    format!(
                        "Game helper {} is disabled or not yet qualified for the adopted Luau target",
                        usage.name
                    )
                },
            ));
            continue;
        };
        if reassigned(&usage.name) || reassigned("require") {
            errors.push(diagnostic(
                path,
                usage.use_span.to_source_span(source),
                format!(
                    "Cannot inject host helper {} with a reassigned runtime binding",
                    usage.name
                ),
            ));
            continue;
        }
        if let Some(range) = byte_range(source, usage.use_span) {
            // A collapsed actual host constructor call no longer needs the
            // authored vec2 binding. Other surviving uses keep its alias.
            if usage.name == crate::vector::CONSTRUCTOR_NAME
                && fused_factory.is_some()
                && eliminated_vec2_use(&range)
            {
                continue;
            }
            helpers
                .entry(usage.name.as_str())
                .or_insert((runtime, range));
        } else {
            errors.push(diagnostic(path, None, "Host helper has no authored range"));
        }
    }
    for (name, (runtime, range)) in helpers {
        host.push(LuauLoweringOperation {
            kind: LuauOperationKind::HostImport,
            range: 0..0,
            segments: vec![LuauEmissionPart::Generated {
                text: if let Some(factory) =
                    fused_factory.filter(|_| name == crate::vector::CONSTRUCTOR_NAME)
                {
                    format!("local {name} = {factory}\n")
                } else {
                    format!(
                        "local {name} = require({}){}\n",
                        quote_lua(runtime),
                        match name {
                            crate::state_machine::CONSTRUCTOR_NAME => ".create",
                            crate::input::CONSTRUCTOR_NAME => ".new",
                            _ => "",
                        }
                    )
                },
                anchor: Some(range),
                kind: LuauOperationKind::HostImport,
            }],
        });
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(QualifiedLuauModule {
        plan,
        approved,
        host,
    })
}

/// Hard target restrictions are the same in CLI, editor, API and MCP. This
/// intentionally does not generate Lua or optional annotation metadata.
pub fn luau_target_diagnostics(
    path: &Path,
    source: &str,
    workspace: &ProjectWorkspace,
    analysis: &LuauProjectAnalysis,
) -> Vec<Diagnostic> {
    qualify_luau_target(path, source, workspace, analysis, false)
        .err()
        .unwrap_or_default()
}

/// Standard iterator support requires an actual upstream function TypeId or
/// a stock iterator identity in nocheck. Emit only exactly qualified plans.
pub fn emit_luau_project_module(
    path: &Path,
    source: &str,
    workspace: &ProjectWorkspace,
    analysis: &LuauProjectAnalysis,
) -> Result<LuauEmission, Vec<Diagnostic>> {
    let QualifiedLuauModule {
        plan,
        approved,
        host,
    } = qualify_luau_target(
        path,
        source,
        workspace,
        analysis,
        workspace.config().emit.annotation_mode == crate::AnnotationMode::Luacats,
    )?;
    let emission = apply_luau_plan_with_host_operations(source, &plan, &approved, &host)
        .map_err(|error| vec![diagnostic(path, None, error.to_string())])?;
    validate_emitted_lua51(path, &emission.lua.code)?;
    Ok(emission)
}

/// Pure validation shared by production emission and the source fuzz gate.
/// This is the stock Lua 5.1 output parser, not the legacy Tua authoring
/// parser or its unrelated semantic/lexical resource limits.
#[doc(hidden)]
pub fn validate_emitted_lua51(path: &Path, source: &str) -> Result<(), Vec<Diagnostic>> {
    // Full Moon is used only as the existing Lua 5.1 output validator, not
    // as an authoring grammar or another Luau compiler/type checker.
    let validated = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        full_moon::parse_fallible(source, full_moon::ast::LuaVersion::lua51()).into_result()
    }))
    .map_err(|_| {
        vec![diagnostic(
            path,
            None,
            "Could not safely validate generated Lua 5.1 output",
        )]
    })?;
    validated.map_err(|errors| {
        vec![diagnostic(
            path,
            None,
            format!("Generated output is not Lua 5.1: {errors:?}"),
        )]
    })?;
    Ok(())
}
