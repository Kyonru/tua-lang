//! Catalog edits are textual proposals over the captured literal-table AST.
use super::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum TranslationValue {
    Text(String),
    Plural(BTreeMap<String, String>),
}

impl TranslationValue {
    pub(crate) fn from_catalog(value: &CatalogValue) -> Option<Self> {
        match value {
            CatalogValue::Text(text) => Some(Self::Text(text.clone())),
            CatalogValue::Plural(forms) => Some(Self::Plural(forms.clone())),
            _ => None,
        }
    }

    pub(crate) fn texts(&self) -> Vec<&str> {
        match self {
            Self::Text(text) => vec![text],
            Self::Plural(forms) => forms.values().map(String::as_str).collect(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranslationChange {
    pub key: String,
    pub locale: String,
    pub expected_source: Option<String>,
    pub expected: Option<TranslationValue>,
    pub value: TranslationValue,
}

#[derive(Clone, Debug)]
pub struct TranslationProposal {
    pub path: PathBuf,
    pub source: String,
    pub proposed: String,
}

fn quote(value: &str) -> String {
    let mut result = String::from("\"");
    for character in value.chars() {
        match character {
            '\\' => result.push_str("\\\\"),
            '"' => result.push_str("\\\""),
            character if character.is_ascii_control() => {
                result.push_str(&format!("\\{:03}", character as u32))
            }
            character => result.push(character),
        }
    }
    result.push('"');
    result
}

fn field_literal(key: &str, value: &str) -> String {
    format!("[{}] = {value}", quote(key))
}

fn literal(value: &TranslationValue) -> String {
    match value {
        TranslationValue::Text(value) => quote(value),
        TranslationValue::Plural(forms) => format!(
            "{{ {} }}",
            forms
                .iter()
                .map(|(key, text)| field_literal(key, &quote(text)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn byte(source: &str, position: full_moon::tokenizer::Position) -> Result<usize, String> {
    crate::source_text::byte_for_position(source, SourcePosition::from_full_moon(position))
        .ok_or_else(|| "Invalid catalog source location".to_owned())
}

fn insert_field(source: &str, table: &TableConstructor, field: &str) -> Result<String, String> {
    // A computed key could alias the requested key at runtime.
    if table
        .fields()
        .iter()
        .any(|field| field_key(field).is_none())
    {
        return Err("Cannot insert into a catalog with computed keys or array entries".into());
    }
    let (_, end) = table.range().ok_or("Missing catalog table range")?;
    let mut closing = byte(source, end)?
        .checked_sub(1)
        .ok_or("Missing catalog closing brace")?;
    if source.as_bytes().get(closing) != Some(&b'}') {
        return Err("Missing catalog closing brace".into());
    }
    let mut result = source.to_owned();
    if let Some(last) = table.fields().pairs().last() {
        if last.punctuation().is_none() {
            let (_, end) = last.value().range().ok_or("Missing catalog field range")?;
            let position = byte(source, end)?;
            result.insert(position, ',');
            closing += 1;
        }
    }
    let line_start = result[..closing].rfind('\n').map_or(0, |start| start + 1);
    let indent = &result[line_start..closing];
    let insertion = if indent.chars().all(|ch| matches!(ch, ' ' | '\t')) {
        let newline = if result.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let text = format!("{indent}  {field},{newline}");
        (line_start, text)
    } else {
        (closing, format!(" {field}, "))
    };
    result.insert_str(insertion.0, &insertion.1);
    Ok(result)
}

fn edit_literal(parsed: &ParsedSource, path: &[&str], value: &str) -> Result<String, String> {
    let Some(LastStmt::Return(statement)) = parsed.ast.nodes().last_stmt() else {
        return Err("Catalog must return a literal table".into());
    };
    let Some(Expression::TableConstructor(root)) = statement.returns().iter().next() else {
        return Err("Catalog must return a literal table".into());
    };
    let mut table = root.as_ref();
    for (index, segment) in path.iter().enumerate() {
        if table
            .fields()
            .iter()
            .any(|field| field_key(field).is_none() && !matches!(field, Field::NoKey(_)))
        {
            return Err("Cannot edit a catalog namespace with computed keys".into());
        }
        let matches = table
            .fields()
            .iter()
            .filter_map(field_key)
            .filter(|(key, _, _)| key == segment)
            .collect::<Vec<_>>();
        match matches.as_slice() {
            [(_, _, expression)] if index == path.len() - 1 => {
                if !matches!(expression, Expression::String(_)) {
                    return Err("Only existing literal strings can be replaced".into());
                }
                let (start, end) = expression.range().ok_or("Missing catalog literal range")?;
                let mut proposed = parsed.source.clone();
                proposed.replace_range(
                    byte(&parsed.source, start)?..byte(&parsed.source, end)?,
                    value,
                );
                return Ok(proposed);
            }
            [(_, _, Expression::TableConstructor(child))] => table = child.as_ref(),
            [] if index > 0 => {
                let nested = path[index + 1..]
                    .iter()
                    .rev()
                    .fold(value.to_owned(), |child, key| {
                        format!("{{ {} }}", field_literal(key, &child))
                    });
                return insert_field(&parsed.source, table, &field_literal(segment, &nested));
            }
            _ => return Err("Catalog contains a missing, dynamic or ambiguous parent".into()),
        }
    }
    Err("Empty translation key".into())
}

pub(crate) fn apply_translation(
    path: &Path,
    source: &str,
    change: &TranslationChange,
) -> Result<String, String> {
    let mut proposed = source.to_owned();
    let key = change.key.split('.').collect::<Vec<_>>();
    let mut segments = vec![change.locale.as_str()];
    segments.extend(key);
    let parse = |text: &str| {
        crate::analysis::luau_i18n::plain_catalog(path, text)
            .ok_or_else(|| "Catalog cannot be parsed as literal Lua".to_owned())
    };
    match (&change.expected, &change.value) {
        (Some(TranslationValue::Plural(old)), TranslationValue::Plural(forms)) => {
            if old.keys().any(|key| !forms.contains_key(key)) {
                return Err("Existing plural forms must be preserved".into());
            }
            for (category, text) in forms {
                if old.get(category) == Some(text) {
                    continue;
                }
                let mut form_path = segments.clone();
                form_path.push(category);
                proposed = edit_literal(&parse(&proposed)?, &form_path, &quote(text))?;
            }
        }
        (Some(TranslationValue::Text(_)), TranslationValue::Text(_)) | (None, _) => {
            proposed = edit_literal(&parse(&proposed)?, &segments, &literal(&change.value))?;
        }
        _ => {
            return Err(
                "Changing an existing translation's scalar/plural shape is unsupported".into(),
            )
        }
    }
    // Re-index the proposal and confirm exactly the requested value is present.
    let parsed = parse(&proposed)?;
    let mut index = CatalogIndex::default();
    index.add_catalog(&change.locale, path.to_path_buf(), Some(&parsed));
    let actual = index
        .entries
        .get(&change.key)
        .and_then(|locales| locales.get(&change.locale))
        .and_then(|entry| TranslationValue::from_catalog(&entry.value));
    if index.duplicate_keys.contains(&change.key) || actual.as_ref() != Some(&change.value) {
        return Err("Proposed catalog edit did not resolve to the requested translation".into());
    }
    Ok(proposed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plural_edits_keep_forms_comments_and_dynamic_neighbors() {
        let path = PathBuf::from("fr.lua");
        let source = "return { fr = { coins = { one = 'Un', -- first form\n other = 'Autres' }, dynamic = function() return 'computed' end } }\n";
        let change = TranslationChange {
            key: "coins".into(),
            locale: "fr".into(),
            expected_source: None,
            expected: Some(TranslationValue::Plural(BTreeMap::from([
                ("one".into(), "Un".into()),
                ("other".into(), "Autres".into()),
            ]))),
            value: TranslationValue::Plural(BTreeMap::from([
                ("one".into(), "Un".into()),
                ("few".into(), "Peu".into()),
                ("other".into(), "Zoé \"dit\"\nBonjour".into()),
            ])),
        };
        let proposal = apply_translation(&path, source, &change).unwrap();
        assert!(proposal.contains("one = 'Un', -- first form"));
        assert!(proposal.contains("dynamic = function() return 'computed' end"));
        assert!(proposal.contains(&quote("Zoé \"dit\"\nBonjour")));
    }
}
