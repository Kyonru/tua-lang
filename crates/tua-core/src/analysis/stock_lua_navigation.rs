use super::luau_spike::{
    LuauBytePosition, LuauDocumentHighlight, LuauEditorLocation, LuauEditorOperation,
    LuauEditorOptions, LuauEditorTextEdit, LuauHighlightKind, LuauQueryDetails,
    LuauReferenceCategory, LuauSpan,
};
use crate::source_text::{
    byte_for_column, column_for_byte, dotted_chain_at_position, line_at, source_identifiers,
    SourceIdentifier,
};
use crate::{LuaDocAnnotationKind, ParsedSource, SourcePosition, SourceSpan};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StockLuaLiteralBinding {
    pub name: String,
    pub ty: &'static str,
    pub selection: SourceSpan,
    pub declaration: SourceSpan,
}

pub(super) fn literal_binding(
    parsed: &ParsedSource,
    position: SourcePosition,
) -> Option<StockLuaLiteralBinding> {
    use crate::definition::source_backed_span;
    let scope = crate::scope::stock_lua_scope_map_with_literals(parsed);
    let parser_position = parsed.raw.parser_position_for_source(position)?;
    let symbol = scope.symbol_at_position(parser_position)?;
    let ty = scope.stock_local_literal(symbol)?;
    let declaration = scope.declaration(symbol)?;
    let selection = scope.symbol_span_at_position(symbol, parser_position)?;
    Some(StockLuaLiteralBinding {
        name: declaration.name.clone(),
        ty,
        selection: source_backed_span(parsed, selection)?,
        declaration: source_backed_span(parsed, declaration.name_span)?,
    })
}

pub(super) fn lexical_query(
    parsed: &ParsedSource,
    position: SourcePosition,
    operation: LuauEditorOperation,
    options: Option<&LuauEditorOptions>,
) -> Option<LuauQueryDetails> {
    use crate::definition::source_backed_span;
    use crate::ScopeDeclarationKind::{Function, Local, Parameter};
    use LuauEditorOperation::{Definition, DocumentHighlights, PrepareRename, References, Rename};

    let scope = crate::scope::stock_lua_scope_map(parsed);
    let parser_position = parsed.raw.parser_position_for_source(position)?;
    let symbol = scope.symbol_at_position(parser_position)?;
    let declaration = scope.declaration(symbol)?;
    let category = match declaration.kind {
        Local => LuauReferenceCategory::Local,
        Parameter => LuauReferenceCategory::Parameter,
        Function => LuauReferenceCategory::Function,
        _ => return None,
    };
    let location = |span| authored_location(parsed, source_backed_span(parsed, span)?);
    if operation == Definition {
        return Some(LuauQueryDetails::Definition {
            locations: vec![location(declaration.name_span)?],
            omitted_targets: Vec::new(),
        });
    }

    let include_declaration = operation != References || options?.include_declaration?;
    let locations = scope
        .references_to_symbol(symbol, include_declaration)
        .into_iter()
        .map(|reference| location(reference.span))
        .collect::<Option<Vec<_>>>()?;
    Some(match operation {
        PrepareRename => {
            let cursor = LuauBytePosition::from_source_position(&parsed.source, position)?;
            let target = locations
                .into_iter()
                .find(|location| location.span.start <= cursor && cursor <= location.span.end)?;
            LuauQueryDetails::PrepareRename {
                target: Some(target),
                placeholder: Some(declaration.name.clone()),
                omission: None,
            }
        }
        References => LuauQueryDetails::References {
            locations,
            omitted_targets: Vec::new(),
            category: Some(category),
        },
        DocumentHighlights => LuauQueryDetails::DocumentHighlights {
            highlights: locations
                .into_iter()
                .map(|location| LuauDocumentHighlight {
                    span: location.span,
                    kind: LuauHighlightKind::Text,
                })
                .collect(),
            omission: None,
        },
        Rename => {
            let new_name = options?.new_name.as_deref()?;
            let omission = if !crate::is_valid_rename_identifier(new_name) {
                Some("Expected a valid replacement local name".to_owned())
            } else if new_name != declaration.name
                && crate::rename::rename_name_conflicts(&parsed.source, new_name, false)
            {
                Some("The replacement name is already used in this Lua file".to_owned())
            } else {
                None
            };
            let edits = if omission.is_some() {
                Vec::new()
            } else {
                locations
                    .into_iter()
                    .map(|location| LuauEditorTextEdit {
                        location,
                        new_text: new_name.to_owned(),
                    })
                    .collect()
            };
            LuauQueryDetails::Rename {
                edits,
                old_name: Some(declaration.name.clone()),
                omission,
            }
        }
        _ => return None,
    })
}

pub(super) fn is_annotation_line(source: &str, line: usize) -> bool {
    line_at(source, line)
        .and_then(|line| line.trim_start().strip_prefix("---"))
        .is_some_and(|comment| comment.trim_start().starts_with('@'))
}

pub(super) fn annotation_query(
    parsed: &ParsedSource,
    position: SourcePosition,
    operation: LuauEditorOperation,
    options: Option<&LuauEditorOptions>,
) -> Option<LuauQueryDetails> {
    if let Some(details) = generic_query(parsed, position, operation, options) {
        return Some(details);
    }
    if operation != LuauEditorOperation::Definition {
        return None;
    }
    let chain = dotted_chain_at_position(&parsed.source, position)?;
    let [identifier] = chain.parts.as_slice() else {
        return None;
    };
    let mut declarations = parsed.lua_doc_annotations.iter().filter_map(|annotation| {
        let (name, span) = match &annotation.kind {
            LuaDocAnnotationKind::Alias(alias) => (&alias.name, alias.name_span),
            LuaDocAnnotationKind::Class(class) => (&class.name, class.name_span),
            _ => return None,
        };
        (name == &identifier.text)
            .then(|| authored_annotation_span(&parsed.source, span))
            .flatten()
    });
    let declaration = declarations.next()?;
    if declarations.next().is_some() {
        return None;
    }
    let is_use = parsed
        .lua_doc_annotations
        .iter()
        .filter(|annotation| {
            (annotation.span.start.line..=annotation.span.end.line).contains(&position.line)
        })
        .flat_map(super::lua_doc_annotation_type_spans)
        .flat_map(|span| type_identifiers(&parsed.source, span))
        .any(|candidate| candidate.span == identifier.span);
    if !is_use && identifier.span != declaration {
        return None;
    }
    Some(LuauQueryDetails::Definition {
        locations: vec![authored_location(parsed, declaration)?],
        omitted_targets: Vec::new(),
    })
}

/// LuaCATS binders live in authored comments, even when their types inform an
/// upstream function contract. Their navigation does not need a type check.
fn generic_query(
    parsed: &ParsedSource,
    position: SourcePosition,
    operation: LuauEditorOperation,
    options: Option<&LuauEditorOptions>,
) -> Option<LuauQueryDetails> {
    use LuauEditorOperation::{Definition, DocumentHighlights, PrepareRename, References, Rename};
    let chain = dotted_chain_at_position(&parsed.source, position)?;
    let identifier = &chain.parts[chain.cursor_index];
    let annotation_position = SourcePosition {
        line: position.line,
        column: identifier.start_byte + 1,
    };
    let group = super::lua_doc_function_annotation_groups(parsed)
        .into_iter()
        .find(|group| {
            group.annotations.iter().any(|annotation| {
                super::span_contains_position(annotation.span, annotation_position)
            })
        })?;
    let parameters = group.annotations.iter().flat_map(|annotation| {
        let LuaDocAnnotationKind::Generic(generic) = &annotation.kind else {
            return [].iter();
        };
        generic.parameters.iter()
    });
    let declaration = parameters
        .clone()
        .find(|parameter| parameter.name == identifier.text)?;
    let declaration_span = authored_annotation_span(&parsed.source, declaration.name_span)?;
    let identifiers = group
        .annotations
        .iter()
        .flat_map(|annotation| super::lua_doc_annotation_type_spans(annotation))
        .flat_map(|span| type_identifiers(&parsed.source, span))
        .collect::<Vec<_>>();
    let is_reference = |candidate: &&SourceIdentifier| candidate.text == declaration.name;
    let uses = identifiers.iter().filter(is_reference);
    if identifier.span != declaration_span
        && !uses
            .clone()
            .any(|candidate| candidate.span == identifier.span)
    {
        return None;
    }
    let location = |span| authored_location(parsed, span);
    if operation == Definition {
        return Some(LuauQueryDetails::Definition {
            locations: vec![location(declaration_span)?],
            omitted_targets: Vec::new(),
        });
    }
    if operation == PrepareRename {
        return Some(LuauQueryDetails::PrepareRename {
            target: Some(location(identifier.span)?),
            placeholder: Some(declaration.name.clone()),
            omission: None,
        });
    }

    let include_declaration = operation != References || options?.include_declaration?;
    let mut spans = uses.map(|candidate| candidate.span).collect::<Vec<_>>();
    if include_declaration {
        spans.push(declaration_span);
    }
    spans.sort_unstable_by_key(|span| (span.start.line, span.start.column));
    spans.dedup();
    let locations = spans
        .into_iter()
        .map(location)
        .collect::<Option<Vec<_>>>()?;

    Some(match operation {
        References => LuauQueryDetails::References {
            locations,
            omitted_targets: Vec::new(),
            category: Some(LuauReferenceCategory::TypeParameter),
        },
        DocumentHighlights => LuauQueryDetails::DocumentHighlights {
            highlights: locations
                .into_iter()
                .map(|location| LuauDocumentHighlight {
                    span: location.span,
                    kind: LuauHighlightKind::Text,
                })
                .collect(),
            omission: None,
        },
        Rename => {
            let new_name = options?.new_name.as_deref()?;
            let conflict = new_name != declaration.name
                && (identifiers
                    .iter()
                    .any(|identifier| identifier.text == new_name)
                    || parameters
                        .clone()
                        .any(|parameter| parameter.name == new_name));
            let omission = if !crate::is_valid_rename_identifier(new_name) {
                Some("Expected a valid replacement type parameter name".to_owned())
            } else if conflict {
                Some("The replacement name is already used in this LuaCATS contract".to_owned())
            } else {
                None
            };
            let edits = if omission.is_none() {
                locations
                    .into_iter()
                    .map(|location| LuauEditorTextEdit {
                        location,
                        new_text: new_name.to_owned(),
                    })
                    .collect()
            } else {
                Vec::new()
            };
            LuauQueryDetails::Rename {
                edits,
                old_name: Some(declaration.name.clone()),
                omission,
            }
        }
        _ => return None,
    })
}

fn authored_location(parsed: &ParsedSource, span: SourceSpan) -> Option<LuauEditorLocation> {
    Some(LuauEditorLocation {
        module: parsed.path.clone(),
        span: LuauSpan {
            start: LuauBytePosition::from_source_position(&parsed.source, span.start)?,
            end: LuauBytePosition::from_source_position(&parsed.source, span.end)?,
        },
        module_entry: false,
    })
}

fn authored_annotation_span(source: &str, span: SourceSpan) -> Option<SourceSpan> {
    let to_authored = |mut position: SourcePosition| {
        let line = line_at(source, position.line)?;
        let byte = position.column.checked_sub(1)?;
        position.column = line.get(..byte)?.chars().count() + 1;
        Some(position)
    };
    Some(SourceSpan {
        start: to_authored(span.start)?,
        end: to_authored(span.end)?,
    })
}

fn type_identifiers(source: &str, span: SourceSpan) -> Vec<SourceIdentifier> {
    let Some(line) = line_at(source, span.start.line) else {
        return Vec::new();
    };
    if span.start.line != span.end.line {
        return Vec::new();
    }
    // LuaCATS annotation spans record byte columns.
    let start = span.start.column.saturating_sub(1);
    let end = span.end.column.saturating_sub(1);
    let Some(ty) = line.get(start..end) else {
        return Vec::new();
    };
    let column = column_for_byte(line, start);
    source_identifiers(ty)
        .into_iter()
        .filter_map(|mut identifier| {
            let before = &ty[..byte_for_column(ty, identifier.span.start.column)];
            let after = &ty[byte_for_column(ty, identifier.span.end.column)..];
            // Qualified names and record/function field labels do not
            // bind to the contract's generic type parameters.
            if before.trim_end().ends_with('.') || after.trim_start().starts_with(['.', ':']) {
                return None;
            }
            for point in [&mut identifier.span.start, &mut identifier.span.end] {
                point.line = span.start.line;
                point.column += column - 1;
            }
            Some(identifier)
        })
        .collect()
}
