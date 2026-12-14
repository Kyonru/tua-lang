//! One catalog for recognized tags, editor explanations and generated guides.
use std::sync::OnceLock;

use crate::source_text::line_at;
use crate::{Hover, SourcePosition, SourceSpan};

#[derive(serde::Deserialize)]
pub(crate) struct AnnotationTag {
    pub name: String,
    pub detail: String,
    pub syntax: String,
    pub description: String,
}

impl AnnotationTag {
    pub fn documentation(&self) -> String {
        format!(
            "```lua\n{}\n```\n\n{}\n\n[Open Tua annotation guide](command:tua.openAnnotationGuide)",
            self.syntax, self.description
        )
    }
}

pub(crate) fn all() -> &'static [AnnotationTag] {
    static TAGS: OnceLock<Vec<AnnotationTag>> = OnceLock::new();
    TAGS.get_or_init(|| {
        serde_json::from_str(include_str!("../resources/annotation-tags.json"))
            .expect("bundled annotation catalog must be valid")
    })
}

pub(crate) fn get(name: &str) -> Option<&'static AnnotationTag> {
    all().iter().find(|tag| tag.name == name)
}

pub(crate) fn hover(source: &str, position: SourcePosition, stock_lua: bool) -> Option<Hover> {
    let line = line_at(source, position.line)?;
    let marker = line.trim_start().strip_prefix("---")?.trim_start();
    let name = marker.strip_prefix('@')?.split_whitespace().next()?;
    let tag = get(name)?;
    let start_column = line[..line.len() - marker.len()].chars().count() + 1;
    let end_column = start_column + 1 + name.len();
    if !(start_column..end_column).contains(&position.column)
        || !crate::parser::is_documentation_comment(source, position.line, stock_lua)
    {
        return None;
    }
    Some(Hover {
        is_markdown: false,
        contents: tag.syntax.clone(),
        span: Some(SourceSpan {
            start: SourcePosition {
                line: position.line,
                column: start_column,
            },
            end: SourcePosition {
                line: position.line,
                column: end_column,
            },
        }),
        documentation: Some(tag.documentation()),
        context: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn annotation_catalog_examples_parse_and_tags_are_unique() {
        let mut names = std::collections::BTreeSet::new();
        for tag in super::all() {
            assert!(names.insert(&tag.name));
            let result = crate::parser::parse_lua_doc_annotations("guide.lua", &tag.syntax);
            assert_eq!(result.annotations.len(), 1, "{}", tag.syntax);
        }
    }
}
