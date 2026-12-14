use std::collections::BTreeMap;
use std::path::PathBuf;

use self::context::{completion_context, CompletionContext};
use crate::lua::{self, LuaItem};
use crate::semantic_domains::BuiltinDomainRegistry;
use crate::source_text::line_at;
use crate::text_match::text_matches;
use crate::{asset, audio, ecs, input, object_pool, signal, state_machine, store};
use crate::{SourcePosition, TextEdit};

pub mod adaptive;
pub(crate) mod context;
pub mod multitoken;
pub mod sequence;

pub use adaptive::{CompletionAdaptiveKey, CompletionAdaptiveMemberStats, CompletionAdaptiveStats};
pub use multitoken::{CompletionMultiTokenConfig, CompletionMultiTokenContextKind};
pub use sequence::{
    CompletionSequenceRanker, CompletionSequenceRankingBudget, CompletionSequenceRankingConfig,
    CompletionSequenceRankingError, CompletionSequenceRankingInput,
    CompletionSequenceRankingProvider,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Completion {
    pub label: String,
    pub kind: CompletionKind,
    pub detail: Option<String>,
    pub documentation: Option<String>,
    pub deprecation: Option<crate::Deprecation>,
    pub insert_text: Option<String>,
    pub filter_text: Option<String>,
    pub is_snippet: bool,
    pub module_path: Option<PathBuf>,
    pub source_module: Option<String>,
    pub additional_text_edits: Vec<TextEdit>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompletionKind {
    Snippet,
    Function,
    TypeAlias,
    Field,
    Keyword,
    Module,
    Variable,
    Value,
}

pub fn completion_replacement_span(
    source: &str,
    position: SourcePosition,
) -> Option<crate::SourceSpan> {
    let context = completion_context(source, position)?;
    let prefix = context.filter_prefix()?;
    let prefix_length = prefix.chars().count();
    let line = line_at(source, position.line)?;
    let cursor = crate::source_text::byte_for_column(line, position.column);
    let string_context = matches!(
        context,
        CompletionContext::StringArgument { .. }
            | CompletionContext::RequirePath { .. }
            | CompletionContext::ImportPath { .. }
    );
    let suffix_length = if string_context {
        let quote = completion_string_quote(source, position)?;
        let mut escaped = false;
        line[cursor..]
            .chars()
            .take_while(|&ch| {
                if escaped {
                    escaped = false;
                    return true;
                }
                if ch == '\\' {
                    escaped = true;
                    return true;
                }
                ch != quote
            })
            .count()
    } else {
        line[cursor..]
            .chars()
            .take_while(|ch| crate::source_text::is_identifier_continue_char(*ch))
            .count()
    };
    (prefix_length > 0 || suffix_length > 0).then_some(crate::SourceSpan {
        start: SourcePosition {
            line: position.line,
            column: position.column.saturating_sub(prefix_length).max(1),
        },
        end: SourcePosition {
            line: position.line,
            column: position.column + suffix_length,
        },
    })
}

fn completion_string_quote(source: &str, position: SourcePosition) -> Option<char> {
    let context = completion_context(source, position)?;
    let prefix = context.filter_prefix()?;
    let line = line_at(source, position.line)?;
    let cursor = crate::source_text::byte_for_column(line, position.column);
    line[..cursor.checked_sub(prefix.len())?]
        .chars()
        .next_back()
        .filter(|ch| matches!(ch, '\'' | '"'))
}

pub(crate) fn escape_completion_string(
    source: &str,
    position: SourcePosition,
    value: &str,
) -> String {
    let Some(quote) = completion_string_quote(source, position) else {
        return value.to_owned();
    };
    let mut result = String::new();
    for ch in value.chars() {
        match ch {
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            ch if ch == quote => {
                result.push('\\');
                result.push(ch);
            }
            ch => result.push(ch),
        }
    }
    result
}

impl CompletionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Snippet => "snippet",
            Self::Function => "function",
            Self::TypeAlias => "typeAlias",
            Self::Field => "field",
            Self::Keyword => "keyword",
            Self::Module => "module",
            Self::Variable => "variable",
            Self::Value => "value",
        }
    }

    pub fn parse_kind(value: &str) -> Option<Self> {
        match value {
            "snippet" => Some(Self::Snippet),
            "function" => Some(Self::Function),
            "typeAlias" => Some(Self::TypeAlias),
            "field" => Some(Self::Field),
            "keyword" => Some(Self::Keyword),
            "module" => Some(Self::Module),
            "variable" => Some(Self::Variable),
            "value" => Some(Self::Value),
            _ => None,
        }
    }
}

fn completion_text_matches(value: &str, prefix: &str) -> bool {
    text_matches(value, prefix)
}

pub(crate) fn syntax_snippet_completions(prefix: &str, include_ecs: bool) -> Vec<Completion> {
    [
        (
            "local",
            None,
            "Lua local declaration",
            "local ${1:name} = ${0:nil}",
        ),
        (
            "local function",
            Some("lfn"),
            "Lua local function declaration",
            "local function ${1:name}(${2})\n  ${0}\nend",
        ),
        (
            "function",
            Some("fn"),
            "Lua function declaration",
            "function ${1:name}(${2})\n  ${0}\nend",
        ),
        (
            "type",
            None,
            "Luau type alias declaration",
            "type ${1:Name} = {\n  ${0}\n}",
        ),
        (
            "if",
            None,
            "Lua if statement",
            "if ${1:condition} then\n  ${0}\nend",
        ),
        (
            "if else",
            Some("ifelse"),
            "Lua if/else statement",
            "if ${1:condition} then\n  ${2}\nelse\n  ${0}\nend",
        ),
        (
            "for",
            Some("fori"),
            "Lua numeric for loop",
            "for ${1:i} = ${2:1}, ${3:n} do\n  ${0}\nend",
        ),
        (
            "for pairs",
            Some("forp"),
            "Lua pairs loop",
            "for ${1:key}, ${2:value} in pairs(${3:table}) do\n  ${0}\nend",
        ),
        (
            "for ipairs",
            Some("forip"),
            "Lua ipairs loop",
            "for ${1:index}, ${2:value} in ipairs(${3:table}) do\n  ${0}\nend",
        ),
        (
            "while",
            None,
            "Lua while loop",
            "while ${1:condition} do\n  ${0}\nend",
        ),
        (
            "repeat",
            None,
            "Lua repeat/until loop",
            "repeat\n  ${1}\nuntil ${0:condition}",
        ),
        ("do", None, "Lua do/end block", "do\n  ${0}\nend"),
        (
            crate::sprite::HELPER_NAME,
            None,
            "Tua sprite sheet helper",
            crate::sprite::sprite_sheet_snippet(),
        ),
        (
            signal::CONSTRUCTOR_NAME,
            None,
            "Tua signal bus helper",
            signal::signal_snippet(),
        ),
        (
            object_pool::CONSTRUCTOR_NAME,
            None,
            "Tua object pool helper",
            object_pool::workflow_snippet(),
        ),
        (
            state_machine::CONSTRUCTOR_NAME,
            None,
            "Tua finite state machine helper",
            state_machine::workflow_snippet(),
        ),
        (
            store::CONSTRUCTOR_NAME,
            None,
            "Tua typed state store helper",
            store::workflow_snippet(),
        ),
        (
            input::CONSTRUCTOR_NAME,
            None,
            "Tua Baton input helper",
            input::workflow_snippet(),
        ),
        (
            audio::CONSTRUCTOR_NAME,
            None,
            "Tua LÖVE audio system",
            audio::workflow_snippet(),
        ),
        (
            "ECS component",
            None,
            "Tua ECS component and world workflow",
            ecs::workflow_snippet(),
        ),
    ]
    .into_iter()
    .filter(|(label, _, _, _)| include_ecs || *label != "ECS component")
    .filter(|(label, filter_text, _, _)| {
        completion_text_matches(label, prefix)
            || filter_text.is_some_and(|filter_text| completion_text_matches(filter_text, prefix))
    })
    .map(|(label, filter_text, detail, insert_text)| Completion {
        label: label.to_owned(),
        kind: CompletionKind::Snippet,
        detail: Some(detail.to_owned()),
        documentation: None,
        deprecation: None,
        insert_text: Some(insert_text.to_owned()),
        filter_text: filter_text.map(str::to_owned),
        is_snippet: true,
        module_path: None,
        source_module: None,
        additional_text_edits: Vec::new(),
    })
    .collect()
}

pub(crate) fn complete_annotation_tags(prefix: &str) -> Vec<Completion> {
    crate::annotation_tags::all()
        .iter()
        .filter(|tag| completion_text_matches(&tag.name, prefix))
        .map(|tag| Completion {
            label: tag.name.clone(),
            kind: CompletionKind::Keyword,
            detail: Some(tag.detail.clone()),
            documentation: Some(tag.documentation()),
            deprecation: None,
            insert_text: None,
            filter_text: None,
            is_snippet: false,
            module_path: None,
            source_module: None,
            additional_text_edits: Vec::new(),
        })
        .collect()
}

pub(crate) fn complete_authored_lua_doc_types(
    annotations: &[crate::LuaDocAnnotation],
    prefix: &str,
) -> Vec<Completion> {
    let mut items = complete_builtin_types(prefix, false)
        .into_iter()
        .map(|item| (item.label.clone(), item))
        .collect::<BTreeMap<_, _>>();
    for annotation in annotations {
        let name = match &annotation.kind {
            crate::LuaDocAnnotationKind::Alias(alias) => &alias.name,
            crate::LuaDocAnnotationKind::Class(class) => &class.name,
            _ => continue,
        };
        if completion_text_matches(name, prefix) {
            items.insert(
                name.clone(),
                Completion {
                    label: name.clone(),
                    kind: CompletionKind::TypeAlias,
                    detail: Some("type alias".to_owned()),
                    documentation: annotation.documentation.clone(),
                    deprecation: None,
                    insert_text: None,
                    filter_text: None,
                    is_snippet: false,
                    module_path: None,
                    source_module: None,
                    additional_text_edits: Vec::new(),
                },
            );
        }
    }
    items.into_values().collect()
}

fn complete_builtin_types(prefix: &str, include_ecs: bool) -> Vec<Completion> {
    ["any", "boolean", "nil", "number", "string", "Readonly"]
        .into_iter()
        .chain(asset::builtin_type_names().iter().copied())
        .chain(lua::love_type_names().iter().copied())
        .chain(BuiltinDomainRegistry::with_ecs(include_ecs).builtin_type_names())
        .filter(|primitive| completion_text_matches(primitive, prefix))
        .map(|primitive| Completion {
            label: primitive.to_owned(),
            kind: CompletionKind::TypeAlias,
            detail: Some("built-in type".to_owned()),
            documentation: None,
            deprecation: None,
            insert_text: None,
            filter_text: None,
            is_snippet: false,
            module_path: None,
            source_module: None,
            additional_text_edits: Vec::new(),
        })
        .collect()
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct DocParameter {
    name: String,
    ty: String,
}

fn matching_close_paren(line: &str, open: usize) -> Option<usize> {
    let mut depth = 0;

    for (index, character) in line[open..].char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;

                if depth == 0 {
                    return Some(open + index);
                }
            }
            _ => {}
        }
    }

    None
}

fn parse_doc_parameter(raw: &str) -> Option<DocParameter> {
    let raw = raw.trim();

    if raw.is_empty() {
        return None;
    }

    if raw == "..." {
        return Some(DocParameter {
            name: "...".to_owned(),
            ty: "any".to_owned(),
        });
    }

    let (name, ty) = raw
        .split_once(':')
        .map(|(name, ty)| (name.trim(), type_prefix(ty.trim())))
        .unwrap_or((raw, "any".to_owned()));

    if name.is_empty() {
        return None;
    }

    Some(DocParameter {
        name: name.trim_end_matches('?').to_owned(),
        ty,
    })
}

fn type_prefix(ty: &str) -> String {
    ty.split("--")
        .next()
        .map(str::trim)
        .filter(|ty| !ty.is_empty())
        .unwrap_or("any")
        .to_owned()
}

fn quoted_string_literal_value(value: &str) -> Option<String> {
    let value = value.trim();
    let quote = value.chars().next()?;

    if !matches!(quote, '\'' | '"') || !value.ends_with(quote) || value.len() < 2 {
        return None;
    }

    Some(value[quote.len_utf8()..value.len() - quote.len_utf8()].to_owned())
}

pub(crate) fn function_call_snippet_from_lua_item(item: LuaItem) -> Option<String> {
    let open = item.detail.find('(')?;
    let close = matching_close_paren(item.detail, open)?;
    let parameters = item.detail[open + 1..close]
        .split(',')
        .filter_map(parse_doc_parameter);
    let mut arguments = Vec::new();
    let mut placeholder = 1;

    for parameter in parameters {
        let Some(argument) = function_call_snippet_argument(&parameter, placeholder) else {
            continue;
        };

        arguments.push(argument);
        placeholder += 1;
    }

    if arguments.is_empty() {
        return Some(format!("{}($0)", item.label));
    }

    Some(format!("{}({})$0", item.label, arguments.join(", ")))
}

fn function_call_snippet_argument(parameter: &DocParameter, placeholder: usize) -> Option<String> {
    let name = parameter.name.trim();

    if name == "..." {
        return Some(format!(
            "${{{placeholder}:{}}}",
            escape_snippet_placeholder("...")
        ));
    }

    let enum_values = lua_enum_choice_values(&parameter.ty);

    if !enum_values.is_empty() {
        let choices = enum_values
            .into_iter()
            .map(|value| escape_snippet_choice(&value))
            .collect::<Vec<_>>()
            .join(",");

        return Some(format!("\"${{{placeholder}|{choices}|}}\""));
    }

    Some(format!(
        "${{{placeholder}:{}}}",
        escape_snippet_placeholder(name)
    ))
}

fn lua_enum_choice_values(type_label: &str) -> Vec<String> {
    let mut values = Vec::new();

    for type_name in type_label.split('|').map(str::trim) {
        if let Some(value) = quoted_string_literal_value(type_name) {
            values.push(value);
        }

        for item in lua::enum_value_items(type_name, "") {
            values.push(item.label.to_owned());
        }
    }

    values.dedup();
    values
}

fn escape_snippet_placeholder(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('$', "\\$")
        .replace('}', "\\}")
}

fn escape_snippet_choice(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace('|', "\\|")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotation_catalog_completions_explain_every_recognized_tag() {
        let completions = complete_annotation_tags("");
        assert_eq!(completions.len(), 18);
        for tag in crate::annotation_tags::all() {
            let item = completions
                .iter()
                .find(|item| item.label == tag.name)
                .unwrap();
            assert!(item
                .documentation
                .as_ref()
                .unwrap()
                .contains(&tag.description));
            assert!(item.insert_text.is_none());
        }
    }
}
