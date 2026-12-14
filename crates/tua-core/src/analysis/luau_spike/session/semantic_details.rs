//! Dense source-backed semantic classifications and document highlights.
//! These are owned upstream AST/type facts, not a second language resolver.

use super::super::{transport, AuthoredLines, LuauError, LuauSpan};
use crate::{SemanticToken, SemanticTokenKind, SemanticTokenModifier};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const MAX_SEMANTIC_TOKENS: usize = 65_536;
const MAX_HIGHLIGHTS: usize = 512;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauSemanticTokenKind {
    TypeAlias,
    Function,
    Variable,
    Parameter,
    Property,
    BuiltinType,
    Global,
    Module,
    Method,
    Class,
    Namespace,
    Event,
    AnnotationTag,
}

impl LuauSemanticTokenKind {
    fn core(self) -> SemanticTokenKind {
        use LuauSemanticTokenKind::*;
        match self {
            TypeAlias => SemanticTokenKind::TypeAlias,
            Function => SemanticTokenKind::Function,
            Variable => SemanticTokenKind::Variable,
            Parameter => SemanticTokenKind::Parameter,
            Property => SemanticTokenKind::Property,
            BuiltinType => SemanticTokenKind::BuiltinType,
            Global => SemanticTokenKind::Global,
            Module => SemanticTokenKind::Module,
            Method => SemanticTokenKind::Method,
            Class => SemanticTokenKind::Class,
            Namespace => SemanticTokenKind::Namespace,
            Event => SemanticTokenKind::Event,
            AnnotationTag => SemanticTokenKind::AnnotationTag,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauSemanticTokenModifier {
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

impl LuauSemanticTokenModifier {
    fn core(self) -> SemanticTokenModifier {
        use LuauSemanticTokenModifier::*;
        match self {
            Declaration => SemanticTokenModifier::Declaration,
            Readonly => SemanticTokenModifier::Readonly,
            Deprecated => SemanticTokenModifier::Deprecated,
            Modification => SemanticTokenModifier::Modification,
            DefaultLibrary => SemanticTokenModifier::DefaultLibrary,
            PropertyChain1 => SemanticTokenModifier::PropertyChain1,
            PropertyChain2 => SemanticTokenModifier::PropertyChain2,
            PropertyChain3 => SemanticTokenModifier::PropertyChain3,
            PropertyChain4 => SemanticTokenModifier::PropertyChain4,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauSemanticToken {
    pub span: LuauSpan,
    pub kind: LuauSemanticTokenKind,
    pub modifiers: Vec<LuauSemanticTokenModifier>,
}

impl LuauSemanticToken {
    /// Convert a validated authored token list to the shared protocol-neutral
    /// representation in one indexed source-lines pass.
    pub fn to_core_tokens(tokens: &[Self], source: &str) -> Option<Vec<SemanticToken>> {
        let lines = AuthoredLines::new(source);
        tokens
            .iter()
            .map(|token| {
                Some(SemanticToken {
                    span: lines.span(token.span)?,
                    kind: token.kind.core(),
                    modifiers: token
                        .modifiers
                        .iter()
                        .map(|modifier| modifier.core())
                        .collect(),
                })
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauHighlightKind {
    Text,
    Read,
    Write,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauDocumentHighlight {
    pub span: LuauSpan,
    pub kind: LuauHighlightKind,
}

pub(super) fn validate_semantic_tokens(
    tokens: &[LuauSemanticToken],
    requested: Option<LuauSpan>,
    source: &str,
) -> Result<(), LuauError> {
    let lines = AuthoredLines::new(source);
    if tokens.len() > MAX_SEMANTIC_TOKENS {
        return Err(transport("Native semantic token count exceeds bound"));
    }
    let mut previous = None;
    for token in tokens {
        if token.span.start >= token.span.end
            || token.span.start.0 != token.span.end.0
            || !lines.contains(token.span)
            || previous.is_some_and(|end| end > token.span.start)
            || requested
                .is_some_and(|range| token.span.end <= range.start || range.end <= token.span.start)
            || token.modifiers.len() > 9
            || token.modifiers.iter().collect::<BTreeSet<_>>().len() != token.modifiers.len()
        {
            return Err(transport(
                "Invalid native semantic token span/order/modifiers",
            ));
        }
        previous = Some(token.span.end);
    }
    Ok(())
}

pub(super) fn validate_document_highlights(
    highlights: &[LuauDocumentHighlight],
    omission: Option<&str>,
    source: &str,
) -> Result<(), LuauError> {
    if let Some(reason) = omission {
        if highlights.is_empty() && !reason.is_empty() && reason.len() <= 8192 {
            return Ok(());
        }
        return Err(transport(
            "Unqualified native highlights returned occurrences",
        ));
    }
    let lines = AuthoredLines::new(source);
    if highlights.len() > MAX_HIGHLIGHTS
        || highlights.iter().any(|highlight| {
            highlight.span.start >= highlight.span.end || !lines.contains(highlight.span)
        })
        || highlights
            .windows(2)
            .any(|pair| pair[0].span.end > pair[1].span.start)
    {
        return Err(transport("Invalid native document highlight ranges"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::luau_spike::LuauBytePosition;

    #[test]
    fn luau_editor_semantic_token_validation_rejects_overlaps_and_split_utf8() {
        let source = "local marker = \"🧪\"; local value = 1\r\n";
        let token = LuauSemanticToken {
            span: LuauSpan {
                start: LuauBytePosition(0, 6),
                end: LuauBytePosition(0, 12),
            },
            kind: LuauSemanticTokenKind::Variable,
            modifiers: vec![LuauSemanticTokenModifier::Declaration],
        };
        assert!(validate_semantic_tokens(std::slice::from_ref(&token), None, source).is_ok());
        assert!(validate_semantic_tokens(&[token.clone(), token.clone()], None, source).is_err());
        let mut invalid = token;
        invalid.span = LuauSpan {
            start: LuauBytePosition(0, 17),
            end: LuauBytePosition(0, 18),
        };
        assert!(validate_semantic_tokens(&[invalid], None, source).is_err());
        assert_eq!(
            serde_json::to_string(&LuauSemanticTokenModifier::PropertyChain1).unwrap(),
            "\"property-chain1\""
        );
    }
}
