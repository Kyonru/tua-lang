//! Owned upstream completion entry metadata. No item kind, expected-type
//! preference, insertion edit or documentation identity is inferred in LSP.
use super::{
    transport, AuthoredLines, LuauAnalysisSourceRole, LuauBytePosition, LuauEditorLocation,
    LuauError, LuauProjectInput, LuauSpan,
};
use crate::SourcePosition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauCompletionEntryKind {
    Property,
    Binding,
    Keyword,
    String,
    Type,
    Module,
    GeneratedFunction,
    DocumentationSnippet,
    RequirePath,
    HotComment,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauCompletionTypeCorrect {
    None,
    Correct,
    CorrectFunctionResult,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauCompletionParentheses {
    None,
    CursorAfter,
    CursorInside,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauCompletionFact {
    pub kind: LuauCompletionEntryKind,
    pub callable: bool,
    pub deprecated: bool,
    pub wrong_index_type: bool,
    pub type_correct: LuauCompletionTypeCorrect,
    pub parentheses: LuauCompletionParentheses,
    pub indexed_with_self: bool,
    /// Host-owned lexical ranking signal, never native type evidence.
    #[serde(skip)]
    pub usage_score: u32,
    /// Byte distance to the checked, visible authored local.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_binding_distance: Option<u32>,
    #[serde(default)]
    pub insert_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    #[serde(default)]
    pub replacement: Option<LuauSpan>,
    #[serde(default)]
    pub documentation_symbol: Option<String>,
    #[serde(default)]
    pub documentation: Option<String>,
    #[serde(default, skip_serializing)]
    pub(crate) documentation_origin: Option<LuauEditorLocation>,
}

impl LuauCompletionFact {
    /// The sort key shared by the suggestion menu and its offline replay.
    pub fn ranking_key(&self) -> (u8, u32, u32) {
        (
            self.ranking_group(),
            u32::MAX - self.usage_score,
            self.local_binding_distance.unwrap_or(u32::MAX),
        )
    }

    pub fn ranking_group(&self) -> u8 {
        if self.deprecated {
            9
        } else if self.wrong_index_type {
            8
        } else {
            match self.type_correct {
                LuauCompletionTypeCorrect::Correct => 0,
                LuauCompletionTypeCorrect::CorrectFunctionResult => 1,
                LuauCompletionTypeCorrect::None => 2,
            }
        }
    }

    /// An actual upstream documentation identity can use the shared stock
    /// catalog. A local function named `print`, or a member reached via a
    /// structurally similar table, cannot acquire standard-library docs.
    pub fn documentation(&self) -> Option<String> {
        if let Some(documentation) = &self.documentation {
            return Some(documentation.clone());
        }
        if let Some(callback) = self.love_callback_item() {
            let mut documentation = crate::lua::documentation_with_love_wiki_link(callback);
            if let Some(parameters) = crate::love_callback::parameter_documentation(callback) {
                if !documentation.is_empty() {
                    documentation.push_str("\n\n");
                }
                documentation.push_str(&parameters);
            }
            return (!documentation.is_empty()).then_some(documentation);
        }
        if let Some(item) = self.love_item() {
            let documentation = crate::lua::documentation_with_love_wiki_link(item);
            return (!documentation.is_empty()).then_some(documentation);
        }
        let symbol = self.documentation_symbol.as_deref()?;
        let global = symbol.strip_prefix("@luau/global/")?;
        let parts = global.split('.').map(str::to_owned).collect::<Vec<_>>();
        let item = crate::lua::hover_item(&parts)?;
        (!item.documentation.is_empty()).then(|| item.documentation.to_owned())
    }

    pub fn love_signature_label(&self) -> Option<&'static str> {
        Some(
            self.love_callback_item()
                .or_else(|| self.love_item())?
                .detail,
        )
    }

    fn love_callback_item(&self) -> Option<crate::lua::LuaItem> {
        let callback = self
            .documentation_symbol
            .as_deref()?
            .strip_prefix("@tua/love/love.")?;
        crate::lua::love_callback_item(callback)
    }

    fn love_item(&self) -> Option<crate::lua::LuaItem> {
        let target = self
            .documentation_symbol
            .as_deref()?
            .strip_prefix("@tua/love/")?;
        if !super::query_details::valid_love_target(target) {
            return None;
        }
        crate::lua::love_documentation_item(target)
    }

    fn attach_love_snippet(&mut self, label: &str) {
        if self.snippet.is_some() {
            return;
        }
        if self.kind == LuauCompletionEntryKind::GeneratedFunction
            && self
                .love_callback_item()
                .is_some_and(|item| item.label == label)
        {
            self.snippet = crate::love_callback::declaration_suffix(label, "$0");
            return;
        }
        if self.parentheses == LuauCompletionParentheses::None
            || self.indexed_with_self
            || self
                .insert_text
                .as_deref()
                .is_some_and(|text| text != label)
        {
            return;
        }
        if let Some(item) = self.love_item().filter(|item| item.label == label) {
            self.snippet = crate::completion::function_call_snippet_from_lua_item(item);
        }
    }
}

pub(super) fn attach_completion_documentation(
    metadata: &mut BTreeMap<String, LuauCompletionFact>,
    input: &LuauProjectInput<'_>,
) -> Result<(), LuauError> {
    let mut by_module = BTreeMap::<_, Vec<_>>::new();
    for (label, item) in metadata {
        item.attach_love_snippet(label);
        if let Some(origin) = item.documentation_origin.take() {
            if origin.module_entry || origin.span.start >= origin.span.end {
                return Err(transport("invalid completion documentation location"));
            }
            by_module
                .entry(origin.module)
                .or_default()
                .push((origin.span, &mut item.documentation));
        }
    }
    if by_module.is_empty() {
        return Ok(());
    }
    let interfaces: BTreeMap<_, _> = input
        .source_overrides
        .iter()
        .filter(|projection| projection.role == LuauAnalysisSourceRole::LuaCatsInterface)
        .map(|projection| (&projection.module, projection))
        .collect();
    for (module, entries) in by_module {
        let projection = interfaces
            .get(&module)
            .ok_or_else(|| transport("completion documentation names an unknown LuaCATS module"))?;
        let documentation = projection
            .exact_generated_documentation(input.snapshot, entries.iter().map(|(span, _)| *span))
            .ok_or_else(|| transport("invalid projected completion documentation coordinates"))?;
        for (span, existing) in entries {
            let Some(description) = documentation.get(&span).copied().flatten().filter(|text| {
                !text.is_empty()
                    && text.len() <= 4096
                    && !text
                        .bytes()
                        .any(|byte| byte.is_ascii_control() && !matches!(byte, b'\t' | b'\n'))
            }) else {
                continue;
            };
            if let Some(existing) = existing {
                if existing.len() + 2 + description.len() <= 65536 {
                    existing.push_str("\n\n");
                    existing.push_str(description);
                }
            } else {
                *existing = Some(description.to_owned());
            }
        }
    }
    Ok(())
}

pub(super) fn validate_completion_metadata(
    completions: &BTreeMap<String, Option<String>>,
    metadata: &BTreeMap<String, LuauCompletionFact>,
    requested: bool,
    position: SourcePosition,
    source: &str,
) -> Result<(), LuauError> {
    if !requested {
        return (completions.is_empty() && metadata.is_empty())
            .then_some(())
            .ok_or_else(|| transport("Unexpected native completion facts"));
    }
    if completions.len() > 8192
        || completions.len() != metadata.len()
        || !completions.keys().eq(metadata.keys())
    {
        return Err(transport(
            "Native completion metadata doesn't match candidates",
        ));
    }
    let cursor = LuauBytePosition::from_source_position(source, position)
        .ok_or_else(|| transport("Invalid native completion cursor"))?;
    let lines = AuthoredLines::new(source);
    let valid_text = |text: &str| {
        !text.is_empty()
            && text.len() <= 65536
            && !text.contains('\0')
            && !text.starts_with("__TuaM1Domain")
    };
    for (label, item) in metadata {
        let valid_filter_kind = |filter: &str| {
            item.kind == LuauCompletionEntryKind::String
                || (item.kind == LuauCompletionEntryKind::DocumentationSnippet
                    && label == "document function"
                    && filter == "---"
                    && item.snippet.is_some())
        };
        if !valid_text(label)
            || (item.local_binding_distance.is_some()
                && item.kind != LuauCompletionEntryKind::Binding)
            || item
                .insert_text
                .as_deref()
                .is_some_and(|text| !valid_text(text) || text.contains("__TuaM1Domain"))
            || item
                .snippet
                .as_deref()
                .is_some_and(|text| !valid_text(text) || text.contains("__TuaM1Domain"))
            // A filter is the authored text it replaces, which keeps
            // recovery candidates visible, or the text it inserts, so a
            // replacement that starts at a quote filters on the quoted value.
            || item.filter_text.as_deref().is_some_and(|filter| {
                !valid_text(filter)
                    || !valid_filter_kind(filter)
                    || item.replacement.is_none_or(|span| {
                        span.start.0 != span.end.0
                            || (source
                                .split('\n')
                                .nth(span.start.0 as usize)
                                .and_then(|line| {
                                    line.get(span.start.1 as usize..span.end.1 as usize)
                                })
                                != Some(filter)
                                && item.insert_text.as_deref() != Some(filter))
                    })
            })
            || item
                .documentation_symbol
                .as_deref()
                .is_some_and(|text| !valid_text(text))
            || item
                .documentation
                .as_deref()
                .is_some_and(|text| !valid_text(text))
            || completions[label]
                .as_deref()
                .is_some_and(|text| !valid_text(text))
            || item.replacement.is_some_and(|span| {
                item.insert_text.is_none()
                    || span.start >= span.end
                    || span.start.0 != span.end.0
                    || cursor < span.start
                    || span.end < cursor
                    || !lines.contains(span)
            })
        {
            return Err(transport("Invalid native completion entry metadata"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn luau_editor_completion_metadata_validates_exact_candidate_range_and_identity() {
        let source = "local _ = actor.\r\n";
        let position = SourcePosition {
            line: 1,
            column: 17,
        };
        let fact = LuauCompletionFact {
            kind: LuauCompletionEntryKind::Property,
            callable: true,
            deprecated: false,
            wrong_index_type: false,
            type_correct: LuauCompletionTypeCorrect::None,
            parentheses: LuauCompletionParentheses::CursorInside,
            indexed_with_self: false,
            usage_score: 0,
            local_binding_distance: None,
            insert_text: Some("[\"attack-miss\"]".into()),
            filter_text: None,
            snippet: None,
            replacement: Some(LuauSpan {
                start: LuauBytePosition(0, 15),
                end: LuauBytePosition(0, 16),
            }),
            documentation_symbol: None,
            documentation: None,
            documentation_origin: None,
        };
        let completions =
            BTreeMap::from([("attack-miss".into(), Some("(number) -> number".into()))]);
        let mut metadata = BTreeMap::from([("attack-miss".into(), fact)]);
        assert!(
            validate_completion_metadata(&completions, &metadata, true, position, source).is_ok()
        );
        assert!(
            validate_completion_metadata(&completions, &metadata, false, position, source).is_err()
        );
        metadata
            .get_mut("attack-miss")
            .unwrap()
            .replacement
            .as_mut()
            .unwrap()
            .start = LuauBytePosition(0, 2);
        metadata
            .get_mut("attack-miss")
            .unwrap()
            .replacement
            .as_mut()
            .unwrap()
            .end = LuauBytePosition(0, 3);
        assert!(
            validate_completion_metadata(&completions, &metadata, true, position, source).is_err()
        );
        assert!(validate_completion_metadata(
            &completions,
            &BTreeMap::new(),
            true,
            position,
            source
        )
        .is_err());
    }

    #[test]
    fn luau_editor_completion_documentation_requires_real_symbol_identity() {
        let mut item: LuauCompletionFact = serde_json::from_value(serde_json::json!({
            "kind":"binding","callable":true,"deprecated":false,"wrongIndexType":false,
            "typeCorrect":"none","parentheses":"none","indexedWithSelf":false
        }))
        .unwrap();
        assert_eq!(item.documentation(), None);
        item.documentation_symbol = Some("@luau/global/print".into());
        assert!(item.documentation().is_some());
        item.documentation_symbol = Some("@unrelated/global/print".into());
        assert_eq!(item.documentation(), None);
    }
}
