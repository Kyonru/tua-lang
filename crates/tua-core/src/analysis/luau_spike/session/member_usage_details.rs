//! Exact lexical member occurrences and autocomplete context from upstream's
//! existing AST walk. These are non-semantic ranking facts, not candidates.
use super::{transport, AuthoredLines, LuauBytePosition, LuauError, LuauSpan};
use crate::SourcePosition;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const MAX_MEMBER_USAGE_SITES: usize = 8192;
const MAX_NAME_BYTES: usize = 256;
pub(super) const MAX_MEMBER_CACHE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauMemberToken {
    pub name: String,
    pub span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauMemberUse {
    pub member: LuauMemberToken,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver: Option<LuauMemberToken>,
    pub call: bool,
    #[serde(default, rename = "assignmentValue")]
    pub assignment_value: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauMemberCompletionContext {
    /// Exact authored access operator and current (possibly incomplete) member.
    pub span: LuauSpan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver: Option<LuauMemberToken>,
}

pub type LuauMemberUses = Arc<Vec<LuauMemberUse>>;

pub(super) mod serde_arc {
    use super::{LuauMemberUse, LuauMemberUses};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;

    pub fn serialize<S: Serializer>(
        value: &LuauMemberUses,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.as_ref().serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<LuauMemberUses, D::Error> {
        Vec::<LuauMemberUse>::deserialize(deserializer).map(Arc::new)
    }
}

fn span_text<'a>(lines: &AuthoredLines<'a>, span: LuauSpan) -> Option<&'a str> {
    (span.start.0 == span.end.0 && lines.contains(span))
        .then(|| {
            lines
                .0
                .get(span.start.0 as usize)?
                .get(span.start.1 as usize..span.end.1 as usize)
        })
        .flatten()
}

fn valid_token(lines: &AuthoredLines<'_>, token: &LuauMemberToken) -> bool {
    !token.name.is_empty()
        && token.name.len() <= MAX_NAME_BYTES
        && token
            .name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && token
            .name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && !token.name.contains("__TuaM1Domain")
        && span_text(lines, token.span) == Some(token.name.as_str())
}

pub(super) fn validate_member_uses(
    uses: &LuauMemberUses,
    limited: bool,
    lines: &AuthoredLines<'_>,
) -> Result<(), LuauError> {
    if uses.len() > MAX_MEMBER_USAGE_SITES
        || limited && !uses.is_empty()
        || uses.iter().any(|usage| {
            !valid_token(lines, &usage.member)
                || usage.receiver.as_ref().is_some_and(|receiver| {
                    !valid_token(lines, receiver) || receiver.span.end > usage.member.span.start
                })
        })
    {
        return Err(transport("Invalid authored member usage facts"));
    }
    Ok(())
}

pub(super) fn member_cache_weight(uses: &LuauMemberUses) -> usize {
    uses.capacity() * std::mem::size_of::<LuauMemberUse>()
        + uses
            .iter()
            .map(|usage| {
                usage.member.name.capacity()
                    + usage
                        .receiver
                        .as_ref()
                        .map_or(0, |receiver| receiver.name.capacity())
            })
            .sum::<usize>()
}

pub(super) fn validate_member_context(
    context: Option<&LuauMemberCompletionContext>,
    requested: bool,
    position: SourcePosition,
    source: &str,
) -> Result<(), LuauError> {
    let Some(context) = context else {
        return Ok(());
    };
    let cursor = LuauBytePosition::from_source_position(source, position)
        .ok_or_else(|| transport("Invalid member ranking cursor"))?;
    let lines = AuthoredLines::new(source);
    if !requested
        || cursor <= context.span.start
        || cursor > context.span.end
        || span_text(&lines, context.span).is_none_or(|text| !text.starts_with(['.', ':']))
        || context.receiver.as_ref().is_some_and(|receiver| {
            !valid_token(&lines, receiver) || receiver.span.end > context.span.start
        })
    {
        return Err(transport("Invalid authored member autocomplete context"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn luau_member_usage_validates_exact_authored_unicode_and_crlf() {
        let source = "-- 🧪\r\nlocal x = player.stats.hp\r\n";
        let token = |name: &str, start, end| LuauMemberToken {
            name: name.into(),
            span: LuauSpan {
                start: LuauBytePosition(1, start),
                end: LuauBytePosition(1, end),
            },
        };
        let usage = LuauMemberUse {
            member: token("stats", 17, 22),
            receiver: Some(token("player", 10, 16)),
            call: false,
            assignment_value: true,
        };
        assert!(validate_member_uses(
            &Arc::new(vec![usage.clone()]),
            false,
            &AuthoredLines::new(source)
        )
        .is_ok());
        let mut invalid = usage.clone();
        invalid.member.name = "other".into();
        assert!(
            validate_member_uses(&Arc::new(vec![invalid]), false, &AuthoredLines::new(source))
                .is_err()
        );
        assert!(
            validate_member_uses(&Arc::new(vec![usage]), true, &AuthoredLines::new(source))
                .is_err()
        );
        let context = LuauMemberCompletionContext {
            span: LuauSpan {
                start: LuauBytePosition(1, 16),
                end: LuauBytePosition(1, 22),
            },
            receiver: Some(token("player", 10, 16)),
        };
        assert!(validate_member_context(
            Some(&context),
            true,
            SourcePosition {
                line: 2,
                column: 18
            },
            source
        )
        .is_ok());
        assert!(validate_member_context(
            Some(&context),
            false,
            SourcePosition {
                line: 2,
                column: 18
            },
            source
        )
        .is_err());
    }
}
