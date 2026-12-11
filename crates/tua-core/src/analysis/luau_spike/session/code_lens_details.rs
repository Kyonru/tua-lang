//! Source-backed declarations for lazy native reference lenses. Enumeration
//! doesn't check reverse dependencies; resolution uses the shared reference
//! query at the exact declaration span and current snapshot revision.
use super::super::{transport, AuthoredLines, LuauError, LuauSpan};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauCodeLensKind {
    ExportedFunction,
    TypeAlias,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauCodeLensFact {
    pub name: String,
    pub kind: LuauCodeLensKind,
    pub span: LuauSpan,
}

pub(super) fn validate_code_lenses(
    lenses: &[LuauCodeLensFact],
    source: &str,
) -> Result<(), LuauError> {
    let lines = AuthoredLines::new(source);
    if lenses.len() > 512
        || lenses.iter().any(|lens| {
            lens.name.is_empty()
                || lens.name.len() > 8192
                || lens.name.contains('\0')
                || lens.name.starts_with("__TuaM1Domain")
                || lens.span.start >= lens.span.end
                || lens.span.start.0 != lens.span.end.0
                || !lines.contains(lens.span)
        })
        || lenses
            .windows(2)
            .any(|lenses| lenses[0].span.end > lenses[1].span.start)
    {
        return Err(transport("Invalid native code lens declaration facts"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::super::LuauBytePosition;
    use super::*;

    #[test]
    fn luau_editor_code_lens_rejects_invalid_or_duplicate_spans() {
        let source = "-- 🧪\r\nexport type Actor = {hp:number}\r\n";
        let lens = LuauCodeLensFact {
            name: "Actor".into(),
            kind: LuauCodeLensKind::TypeAlias,
            span: LuauSpan {
                start: LuauBytePosition(1, 12),
                end: LuauBytePosition(1, 17),
            },
        };
        assert!(validate_code_lenses(std::slice::from_ref(&lens), source).is_ok());
        assert!(validate_code_lenses(&[lens.clone(), lens.clone()], source).is_err());
        let mut invalid = lens;
        invalid.span.start = LuauBytePosition(0, 4);
        assert!(validate_code_lenses(&[invalid], source).is_err());
    }
}
