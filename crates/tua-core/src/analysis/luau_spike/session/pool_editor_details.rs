//! Trusted fixed schema and non-diagnostic constructor wrapping proposals.
use super::super::{transport, AuthoredLines, LuauBytePosition, LuauError, LuauSpan};
use crate::{AssistEdit, AssistKind, CodeAction, SourcePosition, SourceSpan, TextEdit};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauSchemaField {
    pub owner: String,
    pub field: String,
    pub span: LuauSpan,
    #[serde(rename = "type")]
    pub ty: String,
}

impl LuauSchemaField {
    pub fn hover_help(&self) -> &'static str {
        match (self.owner.as_str(), self.field.as_str()) {
            ("Layout", "fit") => "\n\nSize to content plus padding. Wrapped height follows the assigned width. `Layout.box({ height = Layout.fit })`",
            ("Layout", "fill") => "\n\nShare remaining space after minimums. Omitted axes fill with weight 1. `Layout.box({ width = Layout.fill(2) })` gets two shares.",
            ("Layout", "box") => "\n\nNumbers fix an axis. `Layout.box({ width = 120, height = Layout.fit })` fixes width and fits content height.",
            ("LayoutNode", "setWidth") => "\n\n`setWidth(value, minimum?, maximum?)` keeps height. Use `box:setWidth(80)` for a fixed width or `box:setWidth(Layout.fill, 80)` for a minimum of 80.",
            ("LayoutNode", "setHeight") => "\n\n`setHeight(value, minimum?, maximum?)` keeps width. Use `box:setHeight(Layout.fit, 20, 80)` to fit content between 20 and 80.",
            ("LayoutNode", "describe") => "\n\nRead one arranged box without measuring it. Check `width.shortfall` or `height.shortfall` for the limiting axis.",
            ("LayoutNode", "setConstraints") => "\n\nReplace both axes and their limits. `box:setConstraints({ width = 125 })` resets height to fill, even if it was fixed at 40.",
            _ => "",
        }
    }

    /// Exact generated standard Luau catalog page, not an inferred legacy type.
    pub fn document(&self) -> Option<(String, String, SourceSpan)> {
        let (source, span) = if self.owner == "ObjectPoolOptions" {
            crate::analysis::luau_definitions::luau_object_pool_field_document(&self.field)?
        } else {
            let (source, span) =
                crate::analysis::luau_definitions::layout_field_document(&self.owner, &self.field)
                    .or_else(|| {
                        crate::analysis::luau_sprite_schema::field_document(
                            &self.owner,
                            &self.field,
                        )
                    })?;
            (source.to_owned(), span)
        };
        Some((
            format!("tua:/builtins/{}.{}.luau", self.owner, self.field),
            source,
            span,
        ))
    }

    pub(super) fn validate(&self, source: &str, cursor: SourcePosition) -> bool {
        let key = |value: SourcePosition| (value.line, value.column);
        !self.ty.is_empty()
            && self.ty.len() <= 8192
            && self.span.start < self.span.end
            && self.document().is_some()
            && AuthoredLines::new(source)
                .span(self.span)
                .is_some_and(|span| key(span.start) <= key(cursor) && key(cursor) <= key(span.end))
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauPoolWrap {
    pub call_span: LuauSpan,
    pub insert: LuauBytePosition,
    pub pool_name: String,
    pub constructor: String,
    pub indent: String,
}

pub(super) fn validate_pool_wraps(
    wraps: &[LuauPoolWrap],
    omission: Option<&str>,
    source: &str,
) -> Result<(), LuauError> {
    if wraps.len() > 512 || (omission.is_some() && !wraps.is_empty()) {
        return Err(transport("Pool constructor assist count exceeds bound"));
    }
    let lines = AuthoredLines::new(source);
    let raw: Vec<_> = source.split('\n').collect();
    for wrap in wraps {
        let name = wrap.pool_name.as_bytes();
        let line = raw
            .get(wrap.call_span.start.0 as usize)
            .copied()
            .unwrap_or("");
        if name.is_empty()
            || name.len() > 128
            || !(name[0].is_ascii_alphabetic() || name[0] == b'_')
            || !name
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            || wrap.constructor.is_empty()
            || wrap.constructor.len() > 512
            || wrap.constructor.contains(['\r', '\n', '\0'])
            || wrap.indent.len() > 256
            || !wrap.indent.bytes().all(|byte| matches!(byte, b' ' | b'\t'))
            || wrap.insert != LuauBytePosition(wrap.call_span.start.0, 0)
            || wrap.call_span.start.0 != wrap.call_span.end.0
            || wrap.call_span.start >= wrap.call_span.end
            || !lines.contains(wrap.call_span)
            || line.get(wrap.call_span.start.1 as usize..wrap.call_span.end.1 as usize)
                != Some(wrap.constructor.as_str())
            || !line.starts_with(&wrap.indent)
            || !line[wrap.indent.len()..]
                .strip_prefix("local")
                .is_some_and(|rest| rest.as_bytes().first().is_some_and(u8::is_ascii_whitespace))
        {
            return Err(transport("Invalid authored pool constructor assist"));
        }
    }
    Ok(())
}

/// The explicit advisory is selection-gated, never a diagnostic fix-all.
/// The factory text is copied from the exact source-owned checked call.
pub fn adopted_pool_wrap_actions(
    wraps: &[LuauPoolWrap],
    path: &Path,
    source: &str,
    selection: SourceSpan,
) -> Vec<CodeAction> {
    let lines = AuthoredLines::new(source);
    let key = |position: SourcePosition| (position.line, position.column);
    wraps
        .iter()
        .filter_map(|wrap| {
            let call = lines.span(wrap.call_span)?;
            if key(call.end) < key(selection.start) || key(selection.end) < key(call.start) {
                return None;
            }
            let insert = lines.span(LuauSpan {
                start: wrap.insert,
                end: wrap.insert,
            })?;
            let newline = if source
                .split('\n')
                .nth(wrap.insert.0 as usize)?
                .ends_with('\r')
            {
                "\r\n"
            } else {
                "\n"
            };
            let indent = &wrap.indent;
            let name = &wrap.pool_name;
            let constructor = &wrap.constructor;
            let declaration = [
                format!("{indent}local {name} = objectPool({{"),
                format!("{indent}  create = function()"),
                format!("{indent}    return {constructor}"),
                format!("{indent}  end,"),
                format!("{indent}}})"),
                String::new(),
                String::new(),
            ]
            .join(newline);
            Some(CodeAction {
                title: format!("Create objectPool for repeated `{constructor}`"),
                kind: AssistKind::QuickFix,
                edit: AssistEdit {
                    changes: BTreeMap::from([(
                        path.to_path_buf(),
                        vec![
                            TextEdit {
                                path: path.to_path_buf(),
                                span: insert,
                                new_text: declaration,
                            },
                            TextEdit {
                                path: path.to_path_buf(),
                                span: call,
                                new_text: format!("{name}:acquire()"),
                            },
                        ],
                    )]),
                    create_files: Vec::new(),
                },
            })
        })
        .collect()
}
