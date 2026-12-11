//! Owned source-ordered constructor facts from actual native Sprite hooks.
//! These facts are used by target lowering; no source-name matching or
//! reconstruction of a config from printed type strings is involved.

use super::{AuthoredLines, LuauSpan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSpriteKey {
    pub name: String,
    pub span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSpriteMarker {
    pub name: String,
    pub animation: String,
    pub span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSpriteConstruction {
    pub call_span: LuauSpan,
    pub argument_span: LuauSpan,
    pub config_span: LuauSpan,
    pub parenthesized: bool,
    pub animation_keys: Vec<LuauSpriteKey>,
    pub child_keys: Vec<LuauSpriteKey>,
    pub markers: Vec<LuauSpriteMarker>,
    pub qualified: bool,
    pub reason: Option<String>,
}

pub(super) fn validate_sprite_constructions(
    facts: &[LuauSpriteConstruction],
    lines: &AuthoredLines<'_>,
    maximum: usize,
) -> bool {
    let mut count = 0usize;
    let mut calls = BTreeSet::new();
    for fact in facts {
        count = count.saturating_add(
            1 + fact.animation_keys.len() + fact.child_keys.len() + fact.markers.len(),
        );
        if count > maximum
            || !calls.insert(fact.call_span)
            || !lines.contains(fact.call_span)
            || !lines.contains(fact.config_span)
            || !lines.contains(fact.argument_span)
            || fact.argument_span.start < fact.call_span.start
            || fact.argument_span.end > fact.call_span.end
            || fact.qualified != fact.reason.is_none()
            || fact
                .reason
                .as_ref()
                .is_some_and(|reason| reason.is_empty() || reason.len() > 8192)
        {
            return false;
        }
        // A checked single-use nested config table may have been declared
        // earlier in the same module. Its actual key location need not be
        // inside the outer config expression. The native ownership proof
        // establishes the relationship; validate exact authored boundaries.
        let valid_key = |name: &str, span: LuauSpan| name.len() <= 8192 && lines.contains(span);
        let mut animations = BTreeSet::new();
        let mut children = BTreeSet::new();
        for key in &fact.animation_keys {
            if !valid_key(&key.name, key.span) {
                return false;
            }
            if !animations.insert(&key.name) && fact.qualified {
                return false;
            }
        }
        for key in &fact.child_keys {
            if !valid_key(&key.name, key.span) {
                return false;
            }
            if !children.insert(&key.name) && fact.qualified {
                return false;
            }
        }
        if (fact.qualified && fact.animation_keys.is_empty())
            || fact.markers.iter().any(|marker| {
                !valid_key(&marker.name, marker.span)
                    || fact.qualified && !animations.contains(&marker.animation)
            })
        {
            return false;
        }
    }
    true
}

pub use crate::sprite::luau::{
    LuauSpriteEntry, LuauSpriteNode, LuauSpritePreviewFact, LuauSpriteValue,
};

pub(super) fn validate_sprite_previews(
    facts: &[LuauSpritePreviewFact],
    lines: &AuthoredLines<'_>,
    maximum: usize,
) -> bool {
    fn validate_node(
        node: &LuauSpriteNode,
        lines: &AuthoredLines<'_>,
        remaining: &mut usize,
        depth: usize,
        truncated: bool,
    ) -> bool {
        if *remaining == 0
            || depth > 32
            || !lines.contains(node.span)
            || !lines.contains(node.expression_span)
        {
            return false;
        }
        *remaining -= 1;
        match &node.kind {
            LuauSpriteValue::Table { items } => items.iter().all(|item| {
                item.key
                    .as_ref()
                    .is_none_or(|key| validate_node(key, lines, remaining, depth + 1, truncated))
                    && validate_node(&item.value, lines, remaining, depth + 1, truncated)
            }),
            LuauSpriteValue::Number { value } => value.as_f64().is_some_and(f64::is_finite),
            LuauSpriteValue::String { value } => value.len() <= 1024 * 1024,
            LuauSpriteValue::Unqualified => truncated,
            _ => true,
        }
    }
    let mut remaining = maximum.min(16_384);
    let mut calls = BTreeSet::new();
    facts.iter().all(|fact| {
        !fact.name.is_empty()
            && fact.name.len() <= 8192
            && calls.insert(fact.call_span)
            && lines.contains(fact.call_span)
            && lines.contains(fact.name_span)
            && fact.config.expression_span.start >= fact.call_span.start
            && fact.config.expression_span.end <= fact.call_span.end
            && (fact.config.items().is_some() || fact.truncated)
            && validate_node(&fact.config, lines, &mut remaining, 0, fact.truncated)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::luau_spike::LuauBytePosition;

    fn span(line: u32, start: u32, end: u32) -> LuauSpan {
        LuauSpan {
            start: LuauBytePosition(line, start),
            end: LuauBytePosition(line, end),
        }
    }

    #[test]
    fn checked_nested_local_keys_keep_original_source_spans() {
        let source = "local animations = { [\"\"] = {} }\nlocal sheet = factory({ animations = animations })\n";
        let fact = LuauSpriteConstruction {
            call_span: span(1, 14, 50),
            argument_span: span(1, 22, 49),
            config_span: span(1, 22, 49),
            parenthesized: true,
            animation_keys: vec![LuauSpriteKey {
                name: String::new(),
                span: span(0, 22, 24),
            }],
            child_keys: Vec::new(),
            markers: Vec::new(),
            qualified: true,
            reason: None,
        };
        let lines = AuthoredLines::new(source);
        assert!(validate_sprite_constructions(
            std::slice::from_ref(&fact),
            &lines,
            20
        ));
        let mut invalid = fact;
        invalid.animation_keys[0].span = span(2, 0, 2);
        assert!(!validate_sprite_constructions(&[invalid], &lines, 20));
    }
}
