use std::path::PathBuf;

use crate::SourceSpan;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceSymbol {
    pub name: String,
    pub kind: WorkspaceSymbolKind,
    pub path: PathBuf,
    pub range: SourceSpan,
    pub selection_range: SourceSpan,
    pub container_name: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceSymbolKind {
    Class,
    TypeAlias,
    Function,
    Module,
    Local,
    Parameter,
    Field,
    Export,
}

pub(crate) fn symbol_score(symbol: &WorkspaceSymbol, query: &str) -> Option<usize> {
    symbol_name_score(&symbol.name, symbol.container_name.as_deref(), query)
}

pub(crate) fn symbol_name_score(name: &str, container: Option<&str>, query: &str) -> Option<usize> {
    let query = query.trim();

    if query.is_empty() {
        return Some(0);
    }

    let qualified = container.map(|container| format!("{container}.{name}"));

    fuzzy_score(query, name).or_else(|| {
        qualified
            .as_deref()
            .and_then(|qualified| fuzzy_score(query, qualified).map(|score| score + 25))
    })
}

fn fuzzy_score(query: &str, candidate: &str) -> Option<usize> {
    let query = query.to_ascii_lowercase();
    let candidate = candidate.to_ascii_lowercase();

    if let Some(index) = candidate.find(&query) {
        return Some(index);
    }

    let mut last_match = None;
    let mut score = 100usize;
    let mut search_start = 0usize;

    for query_char in query.chars() {
        let (offset, _) = candidate[search_start..]
            .char_indices()
            .find(|(_, candidate_char)| *candidate_char == query_char)?;
        let index = search_start + offset;

        if let Some(last_match) = last_match {
            score += index.saturating_sub(last_match + 1);
        } else {
            score += index;
        }

        last_match = Some(index);
        search_start = index + query_char.len_utf8();
    }

    Some(score)
}
