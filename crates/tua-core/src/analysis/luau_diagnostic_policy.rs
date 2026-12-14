//! Policy adapter for the pinned upstream lint catalog. General language
//! diagnostics are produced by Luau, never by the legacy semantic engine.
use crate::{DiagnosticCode as Code, DiagnosticsConfig};

use super::luau_spike::{LuauAssignmentLintSelection, LuauDiagnosticPolicy, LuauSourceLintOptions};

const STANDARD_UPSTREAM_LINTS: u64 = LuauDiagnosticPolicy::DUPLICATE_LOCAL
    | (1 << 3) // GlobalUsedAsLocal
    | (1 << 6) // MultiLineStatement
    | (1 << 8) // FunctionUnused
    | (1 << 9) // ImportUnused
    | (1 << 10) // BuiltinGlobalWrite, validated against the stock and game catalogs
    | (1 << 11) // PlaceholderRead
    | (1 << 13) // UnknownType, validated against the stock type names
    | (1 << 14) // ForRange
    | (1 << 18) // FormatString, validated against the stock string library
    | (1 << 20) // UninitializedLocal, using Luau's forward dataflow
    | (1 << 21) // DuplicateFunction
    | (1 << 23) // TableOperations with exact stock lexical controls
    | (1 << 25) // MisleadingAndOr
    | (1 << 27) // IntegerParsing
    | (1 << 28); // ComparisonPrecedence

/// Ordinary equivalent rules keep their public Tua IDs. Distinct upstream
/// warnings with no legacy equivalent retain their original name in the
/// owned native result and use the upstream lint category.
pub(super) fn lint_code(name: &str) -> Code {
    match name {
        "UnknownGlobal" => Code::LINT_UNDEFINED_VARIABLE,
        "DeprecatedGlobal" | "DeprecatedApi" => Code::LINT_DEPRECATED_API,
        "GlobalUsedAsLocal" => Code::LINT_GLOBAL_USED_AS_LOCAL,
        "LocalShadow" | "TuaPreferredModuleShadow" => Code::LINT_LOCAL_SHADOW,
        "SameLineStatement" => Code::LINT_SAME_LINE_STATEMENT,
        "MultiLineStatement" => Code::LINT_MULTI_LINE_STATEMENT,
        "LocalUnused" => Code::LINT_UNUSED_LOCAL,
        "FunctionUnused" => Code::LINT_UNUSED_FUNCTION,
        "ImportUnused" => Code::LINT_UNUSED_IMPORT,
        "TuaTypeUnused" => Code::LINT_UNUSED_TYPE,
        "BuiltinGlobalWrite" => Code::LINT_BUILTIN_GLOBAL_WRITE,
        "TuaUnscopedGlobalWrite" => Code::LINT_UNSCOPED_GLOBAL_WRITE,
        "TuaSelfAssignment" => Code::LINT_SELF_ASSIGNMENT,
        "TuaHighCyclomaticComplexity" => Code::LINT_HIGH_CYCLOMATIC_COMPLEXITY,
        "TuaDivideByZero" => Code::LINT_DIVIDE_BY_ZERO,
        "TuaAlmostSwapped" => Code::LINT_ALMOST_SWAPPED,
        "TuaMixedTable" => Code::LINT_MIXED_TABLE,
        "TuaUncalledLocalFunction" => Code::LINT_UNCALLED_LOCAL_FUNCTION,
        "TuaUnusedAssignment" => Code::LINT_UNUSED_ASSIGNMENT,
        "PlaceholderRead" => Code::LINT_PLACEHOLDER_READ,
        "UnreachableCode" => Code::LINT_UNREACHABLE_CODE,
        "TuaLuaTypeName" | "TuaLoveTypeName" => Code::LINT_UNKNOWN_RUNTIME_TYPE,
        "ForRange" => Code::LINT_FOR_RANGE,
        "UnbalancedAssignment" => Code::LINT_ASSIGNMENT_ARITY,
        "TuaUnbalancedLocalDeclaration" => Code::LINT_LOCAL_DECLARATION_ARITY,
        "ImplicitReturn" => Code::LINT_IMPLICIT_RETURN,
        "DuplicateLocal" => Code::LINT_DUPLICATE_LOCAL,
        "FormatString" => Code::LINT_FORMAT_STRING,
        "TableLiteral" => Code::LINT_DUPLICATE_TABLE_KEY,
        "UninitializedLocal" => Code::LINT_UNINITIALIZED_LOCAL,
        "DuplicateFunction" => Code::LINT_DUPLICATE_FUNCTION,
        "TableOperations" => Code::LINT_TABLE_OPERATION,
        "TuaVectorLength" => Code::LINT_VECTOR_LENGTH,
        "TuaJitTableShape" => Code::LINT_JIT_TABLE_SHAPE_DRIFT,
        "TuaJitHotLoop" => Code::LINT_JIT_HOT_LOOP_DYNAMIC_KEY,
        "TuaLoveDotMethod" => Code::LINT_DOT_METHOD_CALL,
        "TuaLoveCallbackOrder" => Code::LINT_LOVE_CALLBACK_ORDER,
        "TuaDocumentDeprecated" => Code::LINT_DEPRECATED_API,
        "TuaDocumentMustUse" => Code::LINT_MUST_USE_RESULT,
        "DuplicateCondition" => Code::LINT_DUPLICATE_IF_CONDITION,
        "MisleadingAndOr" => Code::LINT_MISLEADING_AND_OR,
        "CommentDirective" => Code::LINT_COMMENT_DIRECTIVE,
        "IntegerParsing" => Code::LINT_INTEGER_PRECISION,
        "ComparisonPrecedence" => Code::LINT_COMPARISON_PRECEDENCE,
        _ => Code::LINT_UPSTREAM_LUAU,
    }
}

/// Pinned LinterConfig.h numeric codes. Retain existing opted-in Tua rules
/// during transition; .luaurc can independently enable or disable native
/// lints. The explicit strict lint command enables the complete native set.
pub(super) fn project_policy(config: &DiagnosticsConfig) -> LuauDiagnosticPolicy {
    let mut result = LuauDiagnosticPolicy {
        globals: config.globals.iter().cloned().collect(),
        love_callback_order: config.love_callback_order,
        document_guidance: config.rules,
        unused_type_aliases: config.rules,
        unscoped_global_writes: config.rules,
        preferred_module_shadows: config.rules,
        self_assignments: config.self_assignments,
        assignment_lints: match (config.assignment_arity, config.local_declaration_arity) {
            (true, false) => Some(LuauAssignmentLintSelection::Assignments),
            (false, true) => Some(LuauAssignmentLintSelection::Declarations),
            _ => None,
        },
        source_lints: (config.max_cyclomatic_complexity > 0
            || config.divide_by_zero
            || config.almost_swapped
            || config.mixed_tables
            || config.uncalled_local_functions
            || config.unused_assignments)
            .then_some(LuauSourceLintOptions {
                max_cyclomatic_complexity: config.max_cyclomatic_complexity,
                divide_by_zero: config.divide_by_zero,
                almost_swapped: config.almost_swapped,
                mixed_tables: config.mixed_tables,
                uncalled_local_functions: config.uncalled_local_functions,
                unused_assignments: config.unused_assignments,
            }),
        enabled: if config.rules {
            STANDARD_UPSTREAM_LINTS
        } else if config.duplicate_parameters {
            LuauDiagnosticPolicy::DUPLICATE_LOCAL
        } else {
            0
        },
        duplicate_parameters_only: config.duplicate_parameters && !config.rules,
        ..LuauDiagnosticPolicy::default()
    };
    for (enabled, warning) in [
        (config.undefined_variables, 1),
        (config.unused_locals || config.unused_parameters, 7),
        (config.unused_locals, 8),
        (
            config.assignment_arity || config.local_declaration_arity,
            15,
        ),
        (config.duplicate_keys, 19),
        (config.use_before_definition, 20),
        (config.duplicate_if_conditions, 24),
        (config.impossible_boolean_expressions, 25),
    ] {
        if enabled {
            result.enabled |= 1u64 << warning;
        }
    }
    result
}

/// Protect hard source/target/infrastructure/graph failures before applying
/// opt-in severity and ignore policy. Native ranges stay exactly as supplied.
pub(super) fn apply_project_policy(
    analysis: &super::luau_project::LuauProjectAnalysis,
    snapshot: &crate::vfs::VfsSnapshot,
    config: &DiagnosticsConfig,
    diagnostics: Vec<crate::Diagnostic>,
) -> Vec<crate::Diagnostic> {
    use super::luau_spike::LuauStatus;
    use std::collections::BTreeMap;
    if analysis.analysis.status != LuauStatus::Checked {
        return diagnostics;
    }

    let mut hard = Vec::new();
    let mut soft = BTreeMap::<std::path::PathBuf, Vec<crate::Diagnostic>>::new();
    for diagnostic in diagnostics {
        if diagnostic.code == Some(Code::LINT_VECTOR_LENGTH) && !config.rules {
            continue;
        }
        if protected_from_inline_ignores(&diagnostic) {
            hard.push(diagnostic);
        } else {
            soft.entry(diagnostic.file.clone())
                .or_default()
                .push(diagnostic);
        }
    }
    // Check unused/invalid ignores in the requested file even when no
    // ordinary diagnostics were produced. Dependency ignores are applied
    // to their own returned diagnostics; CLI/API deduplicate the final set.
    soft.entry(analysis.analysis.entry.clone()).or_default();
    for (path, items) in soft {
        let Some(source) = snapshot.source(&path) else {
            hard.extend(config.apply_severity_policy(items));
            continue;
        };
        let lines = source.split('\n').collect::<Vec<_>>();
        let comments = analysis
            .analysis
            .inline_ignore_comments
            .get(&path)
            .into_iter()
            .flatten()
            .filter_map(|span| {
                let line = lines.get(span.start.0 as usize)?;
                let comment = line
                    .get(span.start.1 as usize..span.end.1 as usize)?
                    .strip_prefix("--")?
                    .trim();
                Some((span.start.0 as usize + 1, comment))
            });
        hard.extend(crate::inline_ignore::apply_adopted_inline_ignores(
            &path, source, comments, items, config,
        ));
    }
    hard
}

pub(super) fn protected_from_inline_ignores(diagnostic: &crate::Diagnostic) -> bool {
    use crate::{DiagnosticCategory, DiagnosticSeverity};
    diagnostic.severity == DiagnosticSeverity::Error
        && diagnostic.code.is_some_and(|code| {
            matches!(
                code.category(),
                DiagnosticCategory::Syntax
                    | DiagnosticCategory::LoweringEmission
                    | DiagnosticCategory::ProjectConfig
            ) || code == Code::LINT_MISSING_REQUIRE
        })
}
