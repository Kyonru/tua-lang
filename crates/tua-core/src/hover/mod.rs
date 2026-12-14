use crate::SourceSpan;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hover {
    /// Whether contents already carries Markdown rather than a Tua declaration.
    pub is_markdown: bool,
    pub contents: String,
    pub span: Option<SourceSpan>,
    pub documentation: Option<String>,
    pub context: Vec<String>,
}
