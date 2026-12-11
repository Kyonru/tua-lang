//! Actual upstream require completion context, with an exact authored
//! simple/broken quoted token. The shared project resolver supplies paths.
use super::{transport, AuthoredLines, LuauBytePosition, LuauError, LuauSpan};
use crate::SourcePosition;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LuauRequireQuote {
    Single,
    Double,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauRequireCompletionContext {
    pub prefix: String,
    pub replace: LuauSpan,
    pub quote: LuauRequireQuote,
    pub closed: bool,
    pub type_only: bool,
}

impl LuauRequireQuote {
    pub(crate) fn byte(self) -> u8 {
        match self {
            Self::Single => b'\'',
            Self::Double => b'"',
        }
    }
    pub(crate) fn literal(self, value: &str) -> String {
        let quote = self.byte() as char;
        let mut result = String::from(quote);
        for chr in value.chars() {
            match chr {
                chr if chr == quote || chr == '\\' => {
                    result.push('\\');
                    result.push(chr);
                }
                '\n' => result.push_str("\\n"),
                '\r' => result.push_str("\\r"),
                '\t' => result.push_str("\\t"),
                chr if chr.is_ascii_control() => result.push_str(&format!("\\{:03}", chr as u32)),
                chr => result.push(chr),
            }
        }
        result.push(quote);
        result
    }
}

pub(super) fn validate_require_completion_context(
    context: Option<&LuauRequireCompletionContext>,
    requested: bool,
    position: SourcePosition,
    source: &str,
) -> Result<(), LuauError> {
    let Some(context) = context else {
        return Ok(());
    };
    let lines = AuthoredLines::new(source);
    let cursor = LuauBytePosition::from_source_position(source, position)
        .ok_or_else(|| transport("Invalid native require completion cursor"))?;
    let range = context.replace;
    let spelling = lines
        .0
        .get(range.start.0 as usize)
        .and_then(|line| line.get(range.start.1 as usize..range.end.1 as usize));
    if !requested
        || range.start.0 != range.end.0
        || !lines.contains(range)
        || cursor <= range.start
        || cursor > range.end
        || (context.closed && cursor == range.end)
        || context.prefix.len() > 4096
        || context.prefix.contains(['\0', '\r', '\n'])
        || spelling.is_none_or(|text| {
            text.as_bytes().first() != Some(&context.quote.byte())
                || (context.closed && text.as_bytes().last() != Some(&context.quote.byte()))
                || context.prefix.len()
                    > text
                        .len()
                        .saturating_sub(if context.closed { 2 } else { 1 })
        })
    {
        return Err(transport("Invalid authored require completion context"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn luau_require_completion_context_validates_recovered_unicode_token() {
        let source = "local x = require(\"./🧪\r\n";
        let mut context = LuauRequireCompletionContext {
            prefix: "./🧪".into(),
            replace: LuauSpan {
                start: LuauBytePosition(0, 18),
                end: LuauBytePosition(0, 25),
            },
            quote: LuauRequireQuote::Double,
            closed: false,
            type_only: false,
        };
        let position = SourcePosition {
            line: 1,
            column: 23,
        };
        assert!(
            validate_require_completion_context(Some(&context), true, position, source).is_ok()
        );
        context.closed = true;
        assert!(
            validate_require_completion_context(Some(&context), true, position, source).is_err()
        );
        assert_eq!(LuauRequireQuote::Single.literal("./a'b"), "'./a\\'b'");
    }
}
