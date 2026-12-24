//! Add an asset pipeline to `tua.toml` text, keeping its comments and layout.

use std::path::Path;
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, Value};

/// One `[[asset_pipelines]]` entry to add.
pub struct NewAssetPipeline<'a> {
    pub name: &'a str,
    pub builtin: &'a str,
    pub inputs: &'a [&'a str],
    pub output: &'a str,
}

/// Each pipeline owns its whole directory. Path components ignore internal
/// dots and trailing separators, but retain a leading dot in relative paths.
pub fn outputs_overlap(a: &Path, b: &Path) -> bool {
    let a = a.strip_prefix(".").unwrap_or(a);
    let b = b.strip_prefix(".").unwrap_or(b);
    a.starts_with(b) || b.starts_with(a)
}

/// Append a pipeline, preserving inline arrays with entries or comments.
/// The plain empty placeholder becomes a readable array of tables.
pub fn add_asset_pipeline(source: &str, pipeline: &NewAssetPipeline) -> Result<String, String> {
    let mut document = source
        .parse::<DocumentMut>()
        .map_err(|error| format!("cannot read tua.toml: {error}"))?;
    let existing: Vec<(Option<String>, Option<String>)> = match document.get("asset_pipelines") {
        None => Vec::new(),
        Some(Item::ArrayOfTables(tables)) => tables
            .iter()
            .map(|table| (text(table.get("name")), text(table.get("output"))))
            .collect(),
        Some(Item::Value(Value::Array(array))) => array
            .iter()
            .filter_map(Value::as_inline_table)
            .map(|table| (inline_text(table, "name"), inline_text(table, "output")))
            .collect(),
        Some(_) => return Err("tua.toml: `asset_pipelines` is not a list of tables".to_owned()),
    };
    for (name, output) in &existing {
        if name.as_deref() == Some(pipeline.name) {
            return Err(format!(
                "tua.toml already has an asset pipeline named `{}`",
                pipeline.name
            ));
        }
        if let Some(output) = output
            .as_deref()
            .filter(|path| outputs_overlap(Path::new(path), Path::new(pipeline.output)))
        {
            return Err(format!(
                "tua.toml already has an asset pipeline writing to `{output}`, which overlaps `{}`",
                pipeline.output
            ));
        }
    }
    let mut inputs = Array::new();
    for input in pipeline.inputs {
        inputs.push(*input);
    }
    let commented_key = document
        .key("asset_pipelines")
        .and_then(|key| key.leaf_decor().prefix())
        .and_then(|prefix| prefix.as_str())
        .is_some_and(|prefix| prefix.contains('#'));
    match document.get_mut("asset_pipelines") {
        Some(Item::Value(Value::Array(array)))
            if !array.is_empty() || commented_key || array.to_string().contains('#') =>
        {
            let mut row = InlineTable::new();
            row.insert("name", pipeline.name.into());
            row.insert("builtin", pipeline.builtin.into());
            row.insert("inputs", Value::Array(inputs));
            row.insert("output", pipeline.output.into());
            array.push(Value::InlineTable(row));
        }
        Some(Item::ArrayOfTables(tables)) => tables.push(table(pipeline, inputs)),
        _ => {
            document.remove("asset_pipelines");
            let mut tables = ArrayOfTables::new();
            tables.push(table(pipeline, inputs));
            document.insert("asset_pipelines", Item::ArrayOfTables(tables));
        }
    }
    Ok(document.to_string())
}

fn table(pipeline: &NewAssetPipeline, mut inputs: Array) -> Table {
    for input in inputs.iter_mut() {
        input.decor_mut().set_prefix("\n  ");
    }
    inputs.set_trailing("\n");
    inputs.set_trailing_comma(true);
    let mut table = Table::new();
    table.insert("name", pipeline.name.into());
    table.insert("builtin", pipeline.builtin.into());
    table.insert("inputs", Item::Value(Value::Array(inputs)));
    table.insert("output", pipeline.output.into());
    table
}

fn text(item: Option<&Item>) -> Option<String> {
    item.and_then(Item::as_str).map(str::to_owned)
}

fn inline_text(table: &InlineTable, key: &str) -> Option<String> {
    table.get(key).and_then(Value::as_str).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::{add_asset_pipeline, NewAssetPipeline};

    const ISLAND: NewAssetPipeline = NewAssetPipeline {
        name: "island",
        builtin: "level",
        inputs: &["maps/island.json", "maps/island.ldtk"],
        output: "src/generated/island",
    };

    #[test]
    fn an_empty_list_becomes_a_pipeline_table() {
        let source = "# My game\nsource = \"src\"\nasset_pipelines = []\npackage_pipelines = []\n\n[format]\nindent_width = 2\n";
        let updated = add_asset_pipeline(source, &ISLAND).unwrap();
        assert_eq!(
            updated,
            "# My game\nsource = \"src\"\npackage_pipelines = []\n\n[format]\nindent_width = 2\n\n[[asset_pipelines]]\nname = \"island\"\nbuiltin = \"level\"\ninputs = [\n  \"maps/island.json\",\n  \"maps/island.ldtk\",\n]\noutput = \"src/generated/island\"\n"
        );
        let config = crate::parse_config(&updated).unwrap();
        assert_eq!(config.asset_pipelines.len(), 1);
        assert_eq!(config.asset_pipelines[0].name, "island");
    }

    #[test]
    fn empty_arrays_keep_their_comments() {
        for (before, after) in [("# Keep this pipeline note\n", ""), ("", " # Insert here")] {
            let source = format!("{before}asset_pipelines = []{after}\n# Next\nout = \"build\"\n");
            let updated = add_asset_pipeline(&source, &ISLAND).unwrap();
            assert!(
                updated.starts_with(&format!("{before}asset_pipelines = [{{")),
                "{updated}"
            );
            assert!(
                updated.ends_with(&format!("]{after}\n# Next\nout = \"build\"\n")),
                "{updated}"
            );
            assert_eq!(
                crate::parse_config(&updated).unwrap().asset_pipelines.len(),
                1
            );
        }
    }

    #[test]
    fn existing_pipelines_keep_their_style_and_refuse_a_clash() {
        let tables = "source = \"src\"\n\n[[asset_pipelines]]\nname = \"art\"\ncommand = [\"make\"]\ninputs = [\"art/*\"]\noutput = \"src/art\"\n";
        let updated = add_asset_pipeline(tables, &ISLAND).unwrap();
        assert!(updated.starts_with(tables), "{updated}");
        assert_eq!(
            crate::parse_config(&updated).unwrap().asset_pipelines.len(),
            2
        );

        let inline = "asset_pipelines = [{ name = \"art\", command = [\"make\"], inputs = [\"art/*\"], output = \"src/art\" }]\n";
        let updated = add_asset_pipeline(inline, &ISLAND).unwrap();
        assert!(
            updated.contains("{ name = \"island\", builtin = \"level\""),
            "{updated}"
        );
        assert_eq!(
            crate::parse_config(&updated).unwrap().asset_pipelines.len(),
            2
        );

        let again = add_asset_pipeline(&updated, &ISLAND).unwrap_err();
        assert!(again.contains("named `island`"), "{again}");
        let output = NewAssetPipeline {
            name: "other",
            ..ISLAND
        };
        let clash = add_asset_pipeline(&updated, &output).unwrap_err();
        assert!(
            clash.contains("writing to `src/generated/island`"),
            "{clash}"
        );
    }
}
