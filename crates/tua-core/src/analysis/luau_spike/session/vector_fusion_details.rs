//! Exact source-owned Vec2 optimization recipes from actual checked native
//! nominal TypeIds. These are compiler facts, not inferred type strings.
use super::{AuthoredLines, LuauSpan};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LuauVectorFusions {
    pub constructor: String,
    pub operations: Vec<LuauVectorFusionOperation>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LuauVectorFusionOperation {
    pub span: LuauSpan,
    pub segments: Vec<LuauVectorFusionSegment>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum LuauVectorFusionSegment {
    Copy(LuauVectorFusionCopy),
    Generated(LuauVectorFusionGenerated),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LuauVectorFusionCopy {
    pub copy: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LuauVectorFusionGenerated {
    pub text: String,
    pub anchor: LuauSpan,
}

pub(super) fn validate_vector_fusions(
    facts: &LuauVectorFusions,
    lines: &AuthoredLines<'_>,
    source: &str,
) -> bool {
    if facts.operations.is_empty() {
        return facts.constructor.is_empty();
    }
    if facts.operations.len() > 4096
        || facts.constructor.len() > 128
        || !facts.constructor.starts_with("__tua_vecfusion_")
        || !facts
            .constructor
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        || source.contains(&facts.constructor)
    {
        return false;
    }
    let mut previous = None;
    let mut count = 0usize;
    let mut generated_bytes = 0usize;
    for operation in &facts.operations {
        if operation.span.start >= operation.span.end
            || previous.is_some_and(|end| operation.span.start < end)
            || !lines.contains(operation.span)
            || operation.segments.is_empty()
        {
            return false;
        }
        previous = Some(operation.span.end);
        count = count.saturating_add(operation.segments.len());
        if count > 32_768 {
            return false;
        }
        for segment in &operation.segments {
            let span = match segment {
                LuauVectorFusionSegment::Copy(copy) => copy.copy,
                LuauVectorFusionSegment::Generated(generated) => {
                    generated_bytes = generated_bytes.saturating_add(generated.text.len());
                    if generated.text.is_empty()
                        || generated.text.len() > 1024
                        || generated_bytes > 8 * 1024 * 1024
                        || !generated.text.is_ascii()
                        || generated.text.contains('\0')
                    {
                        return false;
                    }
                    generated.anchor
                }
            };
            if span.start >= span.end
                || operation.span.start > span.start
                || operation.span.end < span.end
                || !lines.contains(span)
            {
                return false;
            }
        }
    }
    true
}
