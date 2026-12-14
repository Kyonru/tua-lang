use crate::parser::{ParsedSource, SourcePosition, SourceSpan};
use crate::source_text::{byte_for_column, line_at};
use crate::{ecs, input, lua, object_pool, signal, sprite, state_machine, store, vector};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticToken {
    pub span: SourceSpan,
    pub kind: SemanticTokenKind,
    pub modifiers: Vec<SemanticTokenModifier>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SemanticTokenKind {
    TypeAlias,
    Function,
    Variable,
    Parameter,
    Property,
    BuiltinType,
    UnresolvedReference,
    Global,
    Module,
    Method,
    Protocol,
    AnnotationTag,
    Class,
    Enum,
    EnumMember,
    Namespace,
    Event,
    Label,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SemanticTokenModifier {
    Declaration,
    Readonly,
    Deprecated,
    Modification,
    DefaultLibrary,
    PropertyChain1,
    PropertyChain2,
    PropertyChain3,
    PropertyChain4,
}

fn semantic_token(span: SourceSpan, kind: SemanticTokenKind, declaration: bool) -> SemanticToken {
    SemanticToken {
        span,
        kind,
        modifiers: semantic_modifiers_for_name("", declaration),
    }
}

pub(crate) fn lua_doc_semantic_tokens(parsed: &ParsedSource) -> Vec<SemanticToken> {
    let mut tokens = Vec::new();

    for annotation in &parsed.lua_doc_annotations {
        match &annotation.kind {
            crate::LuaDocAnnotationKind::Class(class) => {
                tokens.push(semantic_token(
                    class.name_span,
                    SemanticTokenKind::TypeAlias,
                    true,
                ));

                if let Some(span) = class.extends_span {
                    tokens.push(semantic_token(span, SemanticTokenKind::TypeAlias, false));
                }
            }
            crate::LuaDocAnnotationKind::Field(field) => {
                tokens.push(semantic_token(
                    field.name_span,
                    SemanticTokenKind::Property,
                    true,
                ));
                tokens.extend(type_tokens_in_span(&parsed.source, field.type_span));
            }
            crate::LuaDocAnnotationKind::Alias(alias) => {
                tokens.push(semantic_token(
                    alias.name_span,
                    SemanticTokenKind::TypeAlias,
                    true,
                ));
                tokens.extend(type_tokens_in_span(&parsed.source, alias.type_span));
            }
            crate::LuaDocAnnotationKind::Type(type_annotation) => {
                tokens.extend(type_tokens_in_span(
                    &parsed.source,
                    type_annotation.type_span,
                ));
            }
            crate::LuaDocAnnotationKind::Param(param) => {
                tokens.push(semantic_token(
                    param.name_span,
                    SemanticTokenKind::Parameter,
                    true,
                ));
                tokens.extend(type_tokens_in_span(&parsed.source, param.type_span));
            }
            crate::LuaDocAnnotationKind::Return(return_annotation) => {
                for return_ty in &return_annotation.returns {
                    tokens.extend(type_tokens_in_span(&parsed.source, return_ty.type_span));
                }
            }
            crate::LuaDocAnnotationKind::Generic(generic) => {
                for parameter in &generic.parameters {
                    tokens.push(semantic_token(
                        parameter.name_span,
                        SemanticTokenKind::TypeAlias,
                        true,
                    ));

                    if let Some(bound_span) = parameter.bound_span {
                        tokens.extend(type_tokens_in_span(&parsed.source, bound_span));
                    }
                }
            }
            crate::LuaDocAnnotationKind::As(annotation) => {
                tokens.extend(type_tokens_in_span(&parsed.source, annotation.type_span));
            }
            crate::LuaDocAnnotationKind::Overload(annotation) => {
                tokens.extend(type_tokens_in_span(&parsed.source, annotation.type_span));
            }
            crate::LuaDocAnnotationKind::Vararg(annotation) => {
                tokens.extend(type_tokens_in_span(&parsed.source, annotation.type_span));
            }
            crate::LuaDocAnnotationKind::Enum(annotation) => {
                if let Some(span) = annotation.name_span {
                    tokens.push(semantic_token(span, SemanticTokenKind::TypeAlias, true));
                }
            }
            crate::LuaDocAnnotationKind::Meta(_)
            | crate::LuaDocAnnotationKind::Module(_)
            | crate::LuaDocAnnotationKind::Diagnostic(_)
            | crate::LuaDocAnnotationKind::Cast(_)
            | crate::LuaDocAnnotationKind::Deprecated(_)
            | crate::LuaDocAnnotationKind::NoDiscard(_)
            | crate::LuaDocAnnotationKind::Version(_) => {}
        }
    }

    tokens
}

fn type_tokens_in_span(source: &str, span: SourceSpan) -> Vec<SemanticToken> {
    let Some(line) = line_at(source, span.start.line) else {
        return Vec::new();
    };
    let start = byte_for_column(line, span.start.column);
    let end = byte_for_column(line, span.end.column).min(line.len());
    let text = &line[start..end];
    let mut tokens = Vec::new();
    let mut cursor = 0usize;

    while cursor < text.len() {
        let Some((relative_start, _)) = text[cursor..]
            .char_indices()
            .find(|(_, ch)| is_identifier_start(*ch))
        else {
            break;
        };
        let token_start = cursor + relative_start;
        let token_end = text[token_start..]
            .char_indices()
            .find_map(|(offset, ch)| (!is_identifier_continue(ch)).then_some(token_start + offset))
            .unwrap_or(text.len());
        let name = &text[token_start..token_end];
        let after = text[token_end..].trim_start();
        let kind = if after.starts_with(':') || after.starts_with("?:") {
            SemanticTokenKind::Property
        } else if is_builtin_type(name) {
            SemanticTokenKind::BuiltinType
        } else {
            SemanticTokenKind::TypeAlias
        };

        let mut token = semantic_token(
            SourceSpan {
                start: SourcePosition {
                    line: span.start.line,
                    column: span.start.column + token_start,
                },
                end: SourcePosition {
                    line: span.start.line,
                    column: span.start.column + token_end,
                },
            },
            kind,
            kind == SemanticTokenKind::Property,
        );

        if kind == SemanticTokenKind::BuiltinType {
            token.modifiers.push(SemanticTokenModifier::DefaultLibrary);
        }

        tokens.push(token);

        cursor = token_end;
    }

    tokens
}

pub(crate) fn builtin_global_kind(name: &str) -> Option<SemanticTokenKind> {
    if matches!(name, "ecs" | "love") {
        return Some(SemanticTokenKind::Namespace);
    }

    if name == "import" {
        return Some(SemanticTokenKind::Function);
    }

    lua::top_level_items(name)
        .into_iter()
        .find(|item| item.label == name)
        .map(|item| match item.kind {
            lua::LuaItemKind::Function => SemanticTokenKind::Function,
            lua::LuaItemKind::Module => SemanticTokenKind::Namespace,
            lua::LuaItemKind::Value => SemanticTokenKind::Global,
            lua::LuaItemKind::Keyword => SemanticTokenKind::UnresolvedReference,
        })
}

fn is_builtin_type(name: &str) -> bool {
    is_primitive_type(name)
        || name == "Self"
        || lua::love_type_names().contains(&name)
        || vector::builtin_type_names().contains(&name)
        || signal::builtin_type_names().contains(&name)
        || object_pool::builtin_type_names().contains(&name)
        || state_machine::builtin_type_names().contains(&name)
        || store::builtin_type_names().contains(&name)
        || input::builtin_type_names().contains(&name)
        || sprite::builtin_type_names().contains(&name)
        || ecs::builtin_type_names().contains(&name)
}

fn is_primitive_type(text: &str) -> bool {
    matches!(text, "number" | "string" | "boolean" | "nil" | "any")
}

fn semantic_modifiers_for_name(name: &str, declaration: bool) -> Vec<SemanticTokenModifier> {
    let mut modifiers = declaration
        .then_some(SemanticTokenModifier::Declaration)
        .into_iter()
        .collect::<Vec<_>>();

    if looks_like_const_name(name) {
        modifiers.push(SemanticTokenModifier::Readonly);
    }

    modifiers
}

fn looks_like_const_name(name: &str) -> bool {
    let mut has_uppercase = false;
    let mut has_lowercase = false;

    for ch in name.chars() {
        if ch.is_ascii_uppercase() {
            has_uppercase = true;
        } else if ch.is_ascii_lowercase() {
            has_lowercase = true;
        } else if ch != '_' && !ch.is_ascii_digit() {
            return false;
        }
    }

    has_uppercase && !has_lowercase
}

fn is_identifier_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

fn is_identifier_continue(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}
