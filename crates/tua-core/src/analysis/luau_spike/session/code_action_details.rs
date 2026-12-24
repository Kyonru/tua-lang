//! Owned native edit proposals and source-action composition. Native
//! diagnostics/AST qualify the edits; the same effective project diagnostic
//! policy filters ignored or disabled rules before the editor exposes them.

use super::super::{
    transport, AuthoredLines, LuauAnalysis, LuauBytePosition, LuauDiagnosticOrigin, LuauError,
    LuauSpan,
};
use super::{import_source::sorted_import_edits, LuauQueryDetails};
use crate::{
    AssistEdit, AssistKind, CodeAction, Diagnostic, DiagnosticCode, SourcePosition, SourceSpan,
    TextEdit,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauCodeActionCategory {
    UnusedPrefix,
    UnusedDeclaration,
    UnusedImportBinding,
    Unreachable,
    SelfAssignment,
    DuplicateRecordKey,
    PropertyTypo,
    StructuralMethodStubs,
    VectorLength,
    DeprecatedReplacement,
    CaptureResult,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauCodeActionDiagnostic {
    pub origin: LuauDiagnosticOrigin,
    pub code: Option<String>,
    pub span: LuauSpan,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauCodeActionEdit {
    pub span: LuauSpan,
    pub new_text: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauCodeAction {
    pub title: String,
    pub category: LuauCodeActionCategory,
    pub diagnostic: LuauCodeActionDiagnostic,
    pub safe_for_fix_all: bool,
    pub edits: Vec<LuauCodeActionEdit>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum LuauExpressionRefactorKind {
    ExtractLocal,
    ExtractFunction,
    InlineLocal,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauExpressionRefactor {
    kind: LuauExpressionRefactorKind,
    name: String,
    edits: Vec<LuauCodeActionEdit>,
}

pub(super) fn validate_expression_refactors(
    refactors: &[LuauExpressionRefactor],
    omission: Option<&str>,
    source: &str,
) -> Result<(), LuauError> {
    if refactors.is_empty() {
        return Ok(());
    }
    if omission.is_some() || refactors.len() > 512 {
        return Err(transport("Unqualified native expression refactors"));
    }
    let lines = AuthoredLines::new(source);
    for refactor in refactors {
        let valid_edit = |edit: &LuauCodeActionEdit| {
            lines.contains(edit.span)
                && edit.new_text.len() <= 8192
                && !edit.new_text.contains('\0')
        };
        if !identifier(&refactor.name)
            || !(2..=512).contains(&refactor.edits.len())
            || !refactor.edits.iter().all(valid_edit)
        {
            return Err(transport("Invalid native expression refactor edit"));
        }
        let first = &refactor.edits[0];
        let second = &refactor.edits[1];
        let valid = match refactor.kind {
            LuauExpressionRefactorKind::ExtractLocal => {
                refactor.edits.len() == 2
                    && first.span.start == first.span.end
                    && first.span.end < second.span.start
                    && second.span.start < second.span.end
                    && first
                        .new_text
                        .trim_start()
                        .starts_with(&format!("local {} = ", refactor.name))
                    && second.new_text == refactor.name
            }
            LuauExpressionRefactorKind::ExtractFunction => {
                refactor.edits.len() == 2
                    && first.span.start == first.span.end
                    && first.span.end < second.span.start
                    && second.span.start < second.span.end
                    && first
                        .new_text
                        .trim_start()
                        .starts_with(&format!("local function {}(", refactor.name))
                    && second.new_text.starts_with(&format!("{}(", refactor.name))
                    && second.new_text.ends_with(')')
            }
            LuauExpressionRefactorKind::InlineLocal => {
                first.span.start < first.span.end
                    && first.span.start.1 == 0
                    && first.new_text.is_empty()
                    && second.new_text.starts_with('(')
                    && second.new_text.ends_with(')')
                    && refactor.edits[1..].iter().all(|edit| {
                        first.span.end <= edit.span.start
                            && edit.new_text == second.new_text
                            && edit.span.source_slice(source) == Some(refactor.name.as_str())
                    })
            }
        };
        let mut spans = refactor
            .edits
            .iter()
            .map(|edit| edit.span)
            .collect::<Vec<_>>();
        spans.sort_unstable();
        if !valid || spans.windows(2).any(|pair| pair[0].end > pair[1].start) {
            return Err(transport("Invalid native expression refactor shape"));
        }
    }
    Ok(())
}

fn encloses(outer: LuauSpan, inner: LuauSpan) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

fn identifier(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|character| character == '_' || character.is_alphabetic())
        && characters.all(|character| character == '_' || character.is_alphanumeric())
}

pub(super) fn validate_code_actions(
    actions: &[LuauCodeAction],
    omission: Option<&str>,
    source: &str,
) -> Result<(), LuauError> {
    if let Some(reason) = omission {
        if actions.is_empty() && !reason.is_empty() && reason.len() <= 8192 {
            return Ok(());
        }
        return Err(transport("Unqualified code action result carried edits"));
    }
    if actions.len() > 512 {
        return Err(transport("Native code action count exceeds bound"));
    }
    let lines = AuthoredLines::new(source);
    for action in actions {
        let diagnostic = &action.diagnostic;
        let lint = diagnostic.origin == LuauDiagnosticOrigin::Lint
            && matches!(
                diagnostic.code.as_deref(),
                Some("LocalUnused" | "FunctionUnused" | "ImportUnused" | "UnreachableCode")
            );
        let property = diagnostic.origin == LuauDiagnosticOrigin::Type && diagnostic.code.is_none();
        if action.title.is_empty()
            || action.title.len() > 8192
            || diagnostic.message.is_empty()
            || diagnostic.message.len() > 8192
            || diagnostic.span.start >= diagnostic.span.end
            || !lines.contains(diagnostic.span)
            || action.edits.len() != 1
        {
            return Err(transport("Invalid native code action identity"));
        }
        let edit = &action.edits[0];
        if !lines.contains(edit.span) || edit.new_text.len() > 8192 || edit.new_text.contains('\0')
        {
            return Err(transport("Invalid native code action edit range"));
        }
        use LuauCodeActionCategory::*;
        let valid = match action.category {
            UnusedPrefix => {
                lint && action.safe_for_fix_all
                    && edit.new_text == "_"
                    && edit.span.start == diagnostic.span.start
                    && edit.span.start == edit.span.end
            }
            UnusedDeclaration => {
                lint && !action.safe_for_fix_all
                    && edit.new_text.is_empty()
                    && encloses(edit.span, diagnostic.span)
            }
            UnusedImportBinding => {
                lint && diagnostic.code.as_deref() == Some("ImportUnused")
                    && !action.safe_for_fix_all
                    && edit.new_text.is_empty()
                    && encloses(edit.span, diagnostic.span)
            }
            Unreachable => {
                lint && diagnostic.code.as_deref() == Some("UnreachableCode")
                    && !action.safe_for_fix_all
                    && edit.new_text.is_empty()
                    && edit.span == diagnostic.span
            }
            SelfAssignment => {
                diagnostic.origin == LuauDiagnosticOrigin::Lint
                    && diagnostic.code.as_deref() == Some("TuaSelfAssignment")
                    && action.safe_for_fix_all
                    && edit.new_text.is_empty()
                    && encloses(edit.span, diagnostic.span)
                    && edit.span.start.0 == diagnostic.span.start.0
                    && edit.span.start.1 == 0
                    && (edit.span.end.0 == edit.span.start.0
                        || edit.span.end == LuauBytePosition(edit.span.start.0 + 1, 0))
            }
            DuplicateRecordKey => {
                let original = (edit.span.start.0 == edit.span.end.0)
                    .then(|| lines.0.get(edit.span.start.0 as usize))
                    .flatten()
                    .and_then(|line| {
                        line.get(edit.span.start.1 as usize..edit.span.end.1 as usize)
                    });
                diagnostic.origin == LuauDiagnosticOrigin::Lint
                    && diagnostic.code.as_deref() == Some("TableLiteral")
                    && !action.safe_for_fix_all
                    && edit.span == diagnostic.span
                    && identifier(&edit.new_text)
                    && original.is_some_and(|name| {
                        identifier(name)
                            && edit
                                .new_text
                                .strip_prefix(name)
                                .and_then(|suffix| suffix.parse::<usize>().ok())
                                .is_some_and(|suffix| suffix >= 2)
                    })
            }
            VectorLength => {
                let current = (edit.span.start.0 == edit.span.end.0)
                    .then(|| source.split('\n').nth(edit.span.start.0 as usize))
                    .flatten()
                    .and_then(|line| line.get(edit.span.start.1 as usize..edit.span.end.1 as usize))
                    .and_then(|text| text.strip_prefix('#'))
                    .map(str::trim);
                diagnostic.origin == LuauDiagnosticOrigin::Lint
                    && diagnostic.code.as_deref() == Some("TuaVectorLength")
                    && !action.safe_for_fix_all
                    && edit.span == diagnostic.span
                    && current.is_some_and(|operand| {
                        !operand.is_empty()
                            && (edit.new_text == format!("{operand}.length")
                                || edit.new_text == format!("({operand}).length"))
                    })
            }
            DeprecatedReplacement => {
                diagnostic.origin == LuauDiagnosticOrigin::Lint
                    && diagnostic.code.as_deref() == Some("TuaDocumentDeprecated")
                    && !action.safe_for_fix_all
                    && edit.span == diagnostic.span
                    && identifier(&edit.new_text)
            }
            CaptureResult => {
                diagnostic.origin == LuauDiagnosticOrigin::Lint
                    && diagnostic.code.as_deref() == Some("TuaDocumentMustUse")
                    && !action.safe_for_fix_all
                    && edit.span.start == edit.span.end
                    && edit.span.start.0 == diagnostic.span.start.0
                    && edit.span.start <= diagnostic.span.start
                    && edit
                        .new_text
                        .strip_prefix("local ")
                        .and_then(|text| text.strip_suffix(" = "))
                        .is_some_and(identifier)
            }
            PropertyTypo => {
                property
                    && !action.safe_for_fix_all
                    && !edit.new_text.is_empty()
                    && edit.span.start < edit.span.end
                    && encloses(diagnostic.span, edit.span)
            }
            StructuralMethodStubs => {
                property
                    && !action.safe_for_fix_all
                    && encloses(diagnostic.span, edit.span)
                    && diagnostic
                        .span
                        .source_slice(source)
                        .is_some_and(|table| table.starts_with('{') && table.ends_with('}'))
                    && edit
                        .span
                        .source_slice(source)
                        .is_some_and(|text| text.trim().is_empty())
                    && edit.new_text.contains(" = function(")
            }
        };
        if !valid {
            return Err(transport(
                "Native code action edit does not match its qualification",
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauMissingLoveCallback {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before: Option<LuauBytePosition>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauLocalAnnotation {
    binding: LuauSpan,
    #[serde(rename = "type")]
    ty: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum LuauAssetHelper {
    Image,
    Sound,
    Music,
}

impl LuauAssetHelper {
    fn name(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Sound => "sound",
            Self::Music => "music",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauAssetHelperRewrite {
    helper: LuauAssetHelper,
    call: LuauSpan,
    literal: LuauSpan,
}

pub(super) fn validate_asset_helper_rewrites(
    rewrites: &[LuauAssetHelperRewrite],
    omission: Option<&str>,
    source: &str,
) -> Result<(), LuauError> {
    if rewrites.is_empty() {
        return Ok(());
    }
    let lines = AuthoredLines::new(source);
    if omission.is_some()
        || rewrites.len() > 512
        || rewrites.iter().any(|rewrite| {
            !lines.contains(rewrite.call)
                || !lines.contains(rewrite.literal)
                || rewrite.call.start >= rewrite.literal.start
                || rewrite.literal.end > rewrite.call.end
                || !rewrite.literal.source_slice(source).is_some_and(|literal| {
                    literal.len() >= 2 && literal.starts_with(['"', '\'', '['])
                })
        })
    {
        return Err(transport("Invalid native asset helper rewrite"));
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauNamedTableAlias {
    name: String,
    binding: LuauSpan,
    before: LuauBytePosition,
    definition: String,
}

pub(super) fn validate_named_table_aliases(
    aliases: &[LuauNamedTableAlias],
    omission: Option<&str>,
    source: &str,
) -> Result<(), LuauError> {
    if aliases.is_empty() {
        return Ok(());
    }
    let lines = AuthoredLines::new(source);
    if omission.is_some()
        || aliases.len() > 512
        || aliases.iter().any(|alias| {
            let before = alias.before;
            let binding = alias.binding;
            !identifier(&alias.name)
                || before.1 != 0
                || before >= binding.start
                || lines.position(before).is_none()
                || binding.start.0 != binding.end.0
                || !lines
                    .0
                    .get(binding.start.0 as usize)
                    .and_then(|line| line.get(binding.start.1 as usize..binding.end.1 as usize))
                    .is_some_and(identifier)
                || alias.definition.len() > 8192
                || alias.definition.contains(['\0', '\x1f'])
                || !alias
                    .definition
                    .trim_start()
                    .starts_with(&format!("type {} = {{", alias.name))
                || !alias.definition.trim_end().ends_with('}')
        })
    {
        return Err(transport("Invalid native named table type edit"));
    }
    Ok(())
}

fn named_table_alias_action(
    alias: &LuauNamedTableAlias,
    path: &Path,
    lines: &AuthoredLines<'_>,
) -> Option<CodeAction> {
    let before = lines.position(alias.before)?;
    let binding = lines.position(alias.binding.end)?;
    Some(action(
        format!("Generate type `{}` from table literal", alias.name),
        AssistKind::QuickFix,
        path,
        vec![
            TextEdit {
                path: path.to_path_buf(),
                span: SourceSpan {
                    start: before,
                    end: before,
                },
                new_text: alias.definition.clone(),
            },
            TextEdit {
                path: path.to_path_buf(),
                span: SourceSpan {
                    start: binding,
                    end: binding,
                },
                new_text: format!(": {}", alias.name),
            },
        ],
    ))
}

pub(super) fn validate_local_annotations(
    annotations: &[LuauLocalAnnotation],
    omission: Option<&str>,
    source: &str,
    selection: Option<LuauSpan>,
) -> Result<(), LuauError> {
    if annotations.is_empty() {
        return Ok(());
    }
    let lines = AuthoredLines::new(source);
    if omission.is_some()
        || annotations.len() > 512
        || annotations.iter().any(|annotation| {
            let binding = annotation.binding;
            binding.start.0 != binding.end.0
                || !lines
                    .0
                    .get(binding.start.0 as usize)
                    .and_then(|line| line.get(binding.start.1 as usize..binding.end.1 as usize))
                    .is_some_and(identifier)
                || selection
                    .is_some_and(|range| binding.end < range.start || binding.end > range.end)
                || annotation.ty.is_empty()
                || annotation.ty.len() > 8192
                || annotation.ty.contains(['\0', '\x1f'])
        })
    {
        return Err(transport("Invalid native local annotation"));
    }
    Ok(())
}

pub fn adopted_local_annotation_actions<'a>(
    annotations: &'a [LuauLocalAnnotation],
    path: &'a Path,
    source: &'a str,
    selection: SourceSpan,
) -> impl Iterator<Item = CodeAction> + 'a {
    let lines = AuthoredLines::new(source);
    annotations.iter().filter_map(move |annotation| {
        let at = lines.position(annotation.binding.end)?;
        let span = SourceSpan { start: at, end: at };
        if !overlaps(span, selection) {
            return None;
        }
        let new_text = format!(": {}", annotation.ty);
        Some(action(
            format!("Add type annotation `{new_text}`"),
            AssistKind::QuickFix,
            path,
            vec![TextEdit {
                path: path.to_path_buf(),
                span,
                new_text,
            }],
        ))
    })
}

pub(super) fn validate_missing_love_callbacks(
    callbacks: &[LuauMissingLoveCallback],
    omission: Option<&str>,
    source: &str,
) -> Result<(), LuauError> {
    if callbacks.is_empty() {
        return Ok(());
    }
    let order = crate::love_callback::CORE_CALLBACKS;
    let lines = AuthoredLines::new(source);
    if omission.is_some()
        || callbacks.len() > order.len()
        || !order
            .iter()
            .copied()
            .filter(|name| {
                callbacks
                    .iter()
                    .any(|callback| callback.name.as_str() == *name)
            })
            .eq(callbacks.iter().map(|callback| callback.name.as_str()))
        || callbacks.iter().any(|callback| {
            callback.before.is_some_and(|before| {
                before.1 != 0
                    || !lines.contains(LuauSpan {
                        start: before,
                        end: before,
                    })
            })
        })
    {
        return Err(transport("Invalid native LÖVE callback names"));
    }
    Ok(())
}

pub fn adopted_love_callback_action(
    missing: &[LuauMissingLoveCallback],
    path: &Path,
    source: &str,
    requested_kinds: &[AssistKind],
) -> Option<CodeAction> {
    if !requested_kinds.is_empty()
        && !requested_kinds.contains(&AssistKind::SourceCreateLoveCallbacks)
    {
        return None;
    }
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for callback in missing {
        let declaration = crate::love_callback::declaration_suffix(&callback.name, "")?;
        groups
            .entry(callback.before)
            .or_default()
            .push(format!("function love.{declaration}"));
    }
    let lines = AuthoredLines::new(source);
    let mut edits = Vec::with_capacity(groups.len());
    for (at, declarations) in groups {
        let before = if let Some(at) = at {
            Some(lines.span(LuauSpan { start: at, end: at })?.start)
        } else {
            None
        };
        edits.push(crate::code_action::love_callback_declaration_edit(
            path,
            source,
            &declarations,
            before,
        )?);
    }
    edits.sort_by_key(|edit| (edit.span.start.line, edit.span.start.column));
    (!edits.is_empty()).then(|| {
        action(
            "Create missing LOVE callbacks".into(),
            AssistKind::SourceCreateLoveCallbacks,
            path,
            edits,
        )
    })
}

fn overlaps(left: SourceSpan, right: SourceSpan) -> bool {
    let key = |position: crate::SourcePosition| (position.line, position.column);
    key(left.start) <= key(right.end) && key(right.start) <= key(left.end)
}

fn action(title: String, kind: AssistKind, path: &Path, edits: Vec<TextEdit>) -> CodeAction {
    CodeAction {
        title,
        kind,
        edit: AssistEdit {
            changes: BTreeMap::from([(path.to_path_buf(), edits)]),
            create_files: Vec::new(),
        },
    }
}

fn disjoint(mut edits: Vec<TextEdit>) -> Vec<TextEdit> {
    let key = |edit: &TextEdit| {
        (
            edit.span.start.line,
            edit.span.start.column,
            edit.span.end.line,
            edit.span.end.column,
        )
    };
    edits.sort_by_key(key);
    edits.dedup();
    if edits.windows(2).any(|pair| {
        let left = key(&pair[0]);
        let right = key(&pair[1]);
        (left.2, left.3) > (right.0, right.1) || (left.0, left.1) == (right.0, right.1)
    }) {
        // Do not offer an ambiguous aggregate edit. Individual qualified
        // quick fixes remain available.
        return Vec::new();
    }
    edits
}

/// Compose actual native edit proposals only after the shared diagnostic
/// owner applied the project's inline-ignore/severity policy. Explicit
/// source actions can sort checked require groups and remove an unused binding
/// while keeping its runtime call.
pub fn adopted_editor_code_actions(
    analysis: &LuauAnalysis,
    path: &Path,
    source: &str,
    selection: SourceSpan,
    requested_kinds: &[AssistKind],
    effective_diagnostics: &[Diagnostic],
    diagnostics_config: &crate::DiagnosticsConfig,
) -> Vec<CodeAction> {
    let lines = AuthoredLines::new(source);
    let mut result = Vec::new();
    let mut fix_all = Vec::new();
    let mut unused_imports = Vec::new();
    let Some(LuauQueryDetails::CodeActions {
        actions,
        asset_helper_rewrites,
        named_table_aliases,
        expression_refactors,
        ..
    }) = analysis
        .queries
        .first()
        .and_then(|query| query.details.as_ref())
    else {
        return result;
    };
    let wants = |kind| requested_kinds.is_empty() || requested_kinds.contains(&kind);
    if wants(AssistKind::QuickFix) {
        result.extend(expression_refactors.iter().filter_map(|refactor| {
            let title = match refactor.kind {
                LuauExpressionRefactorKind::ExtractLocal => "Extract local",
                LuauExpressionRefactorKind::ExtractFunction => "Extract function",
                LuauExpressionRefactorKind::InlineLocal => "Inline local",
            };
            let edits = refactor
                .edits
                .iter()
                .map(|edit| {
                    Some(TextEdit {
                        path: path.to_path_buf(),
                        span: lines.span(edit.span)?,
                        new_text: edit.new_text.clone(),
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(action(
                format!("{title} `{}`", refactor.name),
                AssistKind::QuickFix,
                path,
                edits,
            ))
        }));
        result.extend(
            named_table_aliases
                .iter()
                .filter_map(|alias| named_table_alias_action(alias, path, &lines)),
        );
        result.extend(asset_helper_rewrites.iter().filter_map(|rewrite| {
            let span = lines.span(rewrite.call)?;
            if !overlaps(span, selection) {
                return None;
            }
            let helper = rewrite.helper.name();
            let literal = rewrite.literal.source_slice(source)?;
            Some(action(
                format!("Rewrite as `{helper}` helper"),
                AssistKind::QuickFix,
                path,
                vec![TextEdit {
                    path: path.to_path_buf(),
                    span,
                    new_text: format!("{helper} {literal}"),
                }],
            ))
        }));
        let diagnostic_range = |diagnostic: &Diagnostic| SourceSpan {
            start: SourcePosition {
                line: diagnostic.line,
                column: diagnostic.column,
            },
            end: SourcePosition {
                line: diagnostic.end_line,
                column: diagnostic.end_column,
            },
        };
        let selected = effective_diagnostics.iter().filter(|diagnostic| {
            diagnostic.file == path && overlaps(diagnostic_range(diagnostic), selection)
        });
        result.extend(crate::code_action::checked_diagnostic_suppression_actions(
            path,
            source,
            diagnostics_config,
            selected.clone().filter(|diagnostic| {
                !crate::analysis::luau_diagnostic_policy::protected_from_inline_ignores(diagnostic)
            }),
        ));
        for diagnostic in selected {
            if diagnostic.code == Some(DiagnosticCode::DOMAIN_LAYOUT) {
                for replacement in ["width", "height", "padding", "gap"] {
                    if diagnostic
                        .message
                        .ends_with(&format!(". Use `{replacement}`"))
                    {
                        result.push(action(
                            format!("Use `{replacement}`"),
                            AssistKind::QuickFix,
                            path,
                            vec![TextEdit {
                                path: path.to_path_buf(),
                                span: diagnostic_range(diagnostic),
                                new_text: replacement.to_owned(),
                            }],
                        ));
                    }
                }
                continue;
            }
            let action = match diagnostic.code {
                Some(DiagnosticCode::DOMAIN_LOVE_CALLBACK) => {
                    crate::code_action::rename_love_callback_action
                }
                Some(DiagnosticCode::LINT_DOT_METHOD_CALL) => {
                    crate::code_action::use_colon_method_call_action
                }
                _ => continue,
            };
            result.extend(action(path, source, diagnostic));
        }
    }
    for candidate in actions {
        let Some(reason) = lines.span(candidate.diagnostic.span) else {
            continue;
        };
        if !effective_diagnostics.iter().any(|diagnostic| {
            diagnostic.file == path
                && diagnostic.message == candidate.diagnostic.message
                && (
                    diagnostic.line,
                    diagnostic.column,
                    diagnostic.end_line,
                    diagnostic.end_column,
                ) == (
                    reason.start.line,
                    reason.start.column,
                    reason.end.line,
                    reason.end.column,
                )
        }) {
            continue;
        }
        let Some(edits) = candidate
            .edits
            .iter()
            .map(|edit| {
                Some(TextEdit {
                    path: path.to_path_buf(),
                    span: lines.span(edit.span)?,
                    new_text: edit.new_text.clone(),
                })
            })
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if candidate.safe_for_fix_all {
            fix_all.extend(edits.iter().cloned());
        }
        if candidate.category == LuauCodeActionCategory::UnusedImportBinding {
            unused_imports.extend(edits.iter().cloned());
        }
        if wants(AssistKind::QuickFix) && overlaps(reason, selection) {
            result.push(action(
                candidate.title.clone(),
                AssistKind::QuickFix,
                path,
                edits,
            ));
        }
    }
    let unused_imports = disjoint(unused_imports);
    if requested_kinds.contains(&AssistKind::SourceSortImports) {
        let sorted = sorted_import_edits(analysis, path, source, &BTreeSet::new());
        if !sorted.is_empty() {
            result.push(action(
                "Sort imports".into(),
                AssistKind::SourceSortImports,
                path,
                sorted,
            ));
        }
    }
    if requested_kinds.contains(&AssistKind::SourceRemoveUnusedImports)
        && !unused_imports.is_empty()
    {
        result.push(action(
            "Remove unused import bindings (preserve require calls and order)".into(),
            AssistKind::SourceRemoveUnusedImports,
            path,
            unused_imports.clone(),
        ));
    }
    if requested_kinds.contains(&AssistKind::SourceOrganizeImports) {
        let barriers = unused_imports
            .iter()
            .map(|edit| edit.span.start.line)
            .collect();
        let sorted = sorted_import_edits(analysis, path, source, &barriers);
        let title = if sorted.is_empty() {
            "Remove unused import bindings (preserve require calls and order)"
        } else {
            "Organize imports"
        };
        let edits = disjoint(unused_imports.into_iter().chain(sorted).collect());
        if !edits.is_empty() {
            result.push(action(
                title.into(),
                AssistKind::SourceOrganizeImports,
                path,
                edits,
            ));
        }
    }
    let fix_all = disjoint(fix_all);
    if requested_kinds.contains(&AssistKind::SourceFixAll) && !fix_all.is_empty() {
        result.push(action(
            "Fix all safe diagnostics".into(),
            AssistKind::SourceFixAll,
            path,
            fix_all,
        ));
    }
    result
}
