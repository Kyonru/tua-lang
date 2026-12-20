use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tua_core::emit::luau::{LuauDebuggerMappingPoint, LuauEmission};
use tua_core::{Diagnostic, LuaLineProvenance};

use crate::error::CliError;
use crate::source::io_diagnostic;
use tua_core::path_security::reject_symlink_path;

const SOURCE_MAP_VERSION: u64 = 1;
const DEBUGGER_SOURCE_MAP_VERSION: u64 = 3;
const BASE64_VLQ: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TracebackSourceMap {
    pub(crate) generated: String,
    pub(crate) source: String,
    pub(crate) lines: BTreeMap<usize, usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct LineMapping {
    generated_line: usize,
    source_line: usize,
}

pub(crate) fn source_map_path_for(output_path: &Path) -> PathBuf {
    output_path.with_extension("lua.map.json")
}

pub(crate) fn debugger_source_map_path_for(output_path: &Path) -> PathBuf {
    output_path.with_extension("lua.map")
}

pub(crate) fn write_source_map(
    project_root: &Path,
    cwd: &Path,
    source_path: &Path,
    output_path: &Path,
    provenance: &[LuaLineProvenance],
    authored: &str,
    generated: &str,
) -> Result<(), Diagnostic> {
    let mappings = line_mappings(provenance);
    let mut map = source_map_json(cwd, source_path, output_path, mappings.clone());
    add_revision_metadata(&mut map, authored, generated);
    let debugger_map = debugger_source_map_json(cwd, source_path, output_path, &mappings);
    write_source_map_artifacts(project_root, output_path, map, debugger_map)
}

/// The Luau renderer supplies exact source-backed byte segments. Preserve the
/// existing traceback JSON contract and serialize standard v3 column points
/// from the same artifact (including explicitly unmapped runtime preludes).
pub(crate) fn write_luau_source_map(
    project_root: &Path,
    cwd: &Path,
    source_path: &Path,
    output_path: &Path,
    emission: &LuauEmission,
) -> Result<(), Diagnostic> {
    let mappings = line_mappings(&emission.lua.provenance);
    let mut map = source_map_json(cwd, source_path, output_path, mappings);
    add_revision_metadata(&mut map, emission.authored_source(), &emission.lua.code);
    let debugger_map = luau_debugger_source_map_json(cwd, source_path, output_path, emission);
    write_source_map_artifacts(project_root, output_path, map, debugger_map)
}

// Hash the exact compiler inputs and emitted Lua, never a later filesystem read.
fn add_revision_metadata(map: &mut Value, authored: &str, generated: &str) {
    map["sourceHash"] = json!(format!("{:x}", Sha256::digest(authored.as_bytes())));
    map["sourceBytes"] = json!(authored.len());
    map["generatedHash"] = json!(format!("{:x}", Sha256::digest(generated.as_bytes())));
}

fn write_source_map_artifacts(
    project_root: &Path,
    output_path: &Path,
    map: Value,
    debugger_map: Value,
) -> Result<(), Diagnostic> {
    let map_path = source_map_path_for(output_path);
    let serialized = serde_json::to_string_pretty(&map)
        .expect("source map JSON should serialize from literal values");

    reject_symlink_path(project_root, &map_path).map_err(|message| {
        Diagnostic::error(&map_path, 1, 1, message).with_code(tua_core::DiagnosticCode::EMIT_IO)
    })?;

    if let Some(parent) = map_path.parent() {
        fs::create_dir_all(parent).map_err(|source| io_diagnostic(parent, source))?;
    }

    crate::atomic_fs::write(&map_path, format!("{serialized}\n"))
        .map_err(|source| io_diagnostic(&map_path, source))?;

    let debugger_map_path = debugger_source_map_path_for(output_path);
    let serialized = serde_json::to_string(&debugger_map)
        .expect("debugger source map JSON should serialize from literal values");

    reject_symlink_path(project_root, &debugger_map_path).map_err(|message| {
        Diagnostic::error(&debugger_map_path, 1, 1, message)
            .with_code(tua_core::DiagnosticCode::EMIT_IO)
    })?;

    crate::atomic_fs::write(&debugger_map_path, format!("{serialized}\n"))
        .map_err(|source| io_diagnostic(&debugger_map_path, source))
}

pub(crate) fn load_traceback_maps(path: &Path) -> Result<Vec<TracebackSourceMap>, CliError> {
    let mut paths = Vec::new();

    collect_source_map_paths(path, &mut paths)?;
    paths.sort();

    paths
        .into_iter()
        .map(|path| load_traceback_map(&path))
        .collect()
}

fn collect_source_map_paths(path: &Path, paths: &mut Vec<PathBuf>) -> Result<(), CliError> {
    if path.is_file() {
        if is_source_map_path(path) {
            paths.push(path.to_path_buf());
        }

        return Ok(());
    }

    if !path.exists() {
        return Err(CliError::usage(format!(
            "source map path not found: {}",
            display_path(path)
        )));
    }

    let entries = fs::read_dir(path).map_err(|source| {
        CliError::usage(format!(
            "failed to read source map directory `{}`: {source}",
            display_path(path)
        ))
    })?;

    for entry in entries {
        let entry = entry.map_err(|source| {
            CliError::usage(format!(
                "failed to read source map directory `{}`: {source}",
                display_path(path)
            ))
        })?;
        let entry_path = entry.path();
        let file_type = entry.file_type().map_err(|source| {
            CliError::usage(format!(
                "failed to inspect source map path `{}`: {source}",
                display_path(&entry_path)
            ))
        })?;

        if file_type.is_dir() {
            collect_source_map_paths(&entry_path, paths)?;
        } else if file_type.is_file() && is_source_map_path(&entry_path) {
            paths.push(entry_path);
        }
    }

    Ok(())
}

fn load_traceback_map(path: &Path) -> Result<TracebackSourceMap, CliError> {
    let contents = fs::read_to_string(path).map_err(|source| {
        CliError::usage(format!(
            "failed to read source map `{}`: {source}",
            display_path(path)
        ))
    })?;
    let value = serde_json::from_str::<Value>(&contents).map_err(|source| {
        CliError::usage(format!(
            "failed to parse source map `{}`: {source}",
            display_path(path)
        ))
    })?;

    parse_traceback_map(path, value)
}

fn parse_traceback_map(path: &Path, value: Value) -> Result<TracebackSourceMap, CliError> {
    if value.get("version").and_then(Value::as_u64) != Some(SOURCE_MAP_VERSION) {
        return Err(invalid_source_map(
            path,
            "unsupported or missing source map version",
        ));
    }

    let generated = value
        .get("generated")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_source_map(path, "missing generated path"))?
        .to_owned();
    let source = value
        .get("source")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_source_map(path, "missing source path"))?
        .to_owned();
    let mappings = value
        .get("lineMappings")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_source_map(path, "missing lineMappings"))?;
    let mut lines = BTreeMap::new();

    for mapping in mappings {
        let generated_line = mapping
            .get("generatedLine")
            .and_then(Value::as_u64)
            .ok_or_else(|| invalid_source_map(path, "line mapping is missing generatedLine"))?
            as usize;
        let source_line = mapping
            .get("sourceLine")
            .and_then(Value::as_u64)
            .ok_or_else(|| invalid_source_map(path, "line mapping is missing sourceLine"))?
            as usize;

        lines.insert(generated_line, source_line);
    }

    Ok(TracebackSourceMap {
        generated,
        source,
        lines,
    })
}

fn invalid_source_map(path: &Path, message: &str) -> CliError {
    CliError::usage(format!(
        "invalid source map `{}`: {message}",
        display_path(path)
    ))
}

fn source_map_json(
    cwd: &Path,
    source_path: &Path,
    output_path: &Path,
    mappings: Vec<LineMapping>,
) -> Value {
    let line_mappings = mappings
        .into_iter()
        .map(|mapping| {
            json!({
                "generatedLine": mapping.generated_line,
                "sourceLine": mapping.source_line,
            })
        })
        .collect::<Vec<_>>();

    json!({
        "version": SOURCE_MAP_VERSION,
        "generated": project_relative_path(cwd, output_path),
        "source": project_relative_path(cwd, source_path),
        "lineMappings": line_mappings,
    })
}

fn debugger_source_map_json(
    cwd: &Path,
    source_path: &Path,
    output_path: &Path,
    mappings: &[LineMapping],
) -> Value {
    debugger_source_map_with_mappings(cwd, source_path, output_path, debugger_mappings(mappings))
}

fn luau_debugger_source_map_json(
    cwd: &Path,
    source_path: &Path,
    output_path: &Path,
    emission: &LuauEmission,
) -> Value {
    debugger_source_map_with_mappings(
        cwd,
        source_path,
        output_path,
        debugger_point_mappings(&emission.debugger_points()),
    )
}

fn debugger_source_map_with_mappings(
    cwd: &Path,
    source_path: &Path,
    output_path: &Path,
    mappings: String,
) -> Value {
    let (source_root, source) = debugger_source_reference(cwd, source_path, output_path);

    json!({
        "version": DEBUGGER_SOURCE_MAP_VERSION,
        "file": output_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("output.lua"),
        "sourceRoot": source_root,
        "sources": [source],
        "names": [],
        "mappings": mappings,
    })
}

fn debugger_source_reference(
    cwd: &Path,
    source_path: &Path,
    output_path: &Path,
) -> (String, String) {
    let relative_source = source_path.strip_prefix(cwd).ok();
    let relative_output_directory = output_path
        .parent()
        .and_then(|parent| parent.strip_prefix(cwd).ok());

    match (relative_source, relative_output_directory) {
        (Some(source), Some(output_directory)) => {
            let depth = output_directory.components().count();
            let source_root = if depth == 0 {
                ".".to_owned()
            } else {
                std::iter::repeat_n("..", depth)
                    .collect::<Vec<_>>()
                    .join("/")
            };

            (source_root, display_path(source))
        }
        _ => (".".to_owned(), display_path(source_path)),
    }
}

fn debugger_mappings(mappings: &[LineMapping]) -> String {
    let Some(last_generated_line) = mappings.last().map(|mapping| mapping.generated_line) else {
        return String::new();
    };
    let mut output = String::new();
    let mut mapping_index = 0;
    let mut previous_source_line = 0_i64;

    for generated_line in 1..=last_generated_line {
        if let Some(mapping) = mappings
            .get(mapping_index)
            .filter(|mapping| mapping.generated_line == generated_line)
        {
            let source_line = mapping.source_line.saturating_sub(1) as i64;
            output.push_str(&encode_vlq(0));
            output.push_str(&encode_vlq(0));
            output.push_str(&encode_vlq(source_line - previous_source_line));
            output.push_str(&encode_vlq(0));
            previous_source_line = source_line;
            mapping_index += 1;
        }

        if generated_line < last_generated_line {
            output.push(';');
        }
    }

    output
}

// V3 mapping points are emitted in generated order by the core renderer.
// The generated column delta resets each line; source line/column delta state
// is retained across lines and unmapped segments, as required by V3.
fn debugger_point_mappings(points: &[LuauDebuggerMappingPoint]) -> String {
    let mut output = String::new();
    let mut line = 1;
    let mut previous_generated_column = 0_i64;
    let mut previous_source_line = 0_i64;
    let mut previous_source_column = 0_i64;
    let mut first = true;

    for point in points {
        while line < point.generated_line {
            output.push(';');
            line += 1;
            previous_generated_column = 0;
            first = true;
        }
        if !first {
            output.push(',');
        }
        first = false;

        let generated_column = point.generated_column as i64;
        output.push_str(&encode_vlq(generated_column - previous_generated_column));
        previous_generated_column = generated_column;
        if let Some(source) = point.source {
            // A single original source per Lua module. V3 source index is 0.
            let source_line = source.line.saturating_sub(1) as i64;
            let source_column = source.column as i64;
            output.push_str(&encode_vlq(0));
            output.push_str(&encode_vlq(source_line - previous_source_line));
            output.push_str(&encode_vlq(source_column - previous_source_column));
            previous_source_line = source_line;
            previous_source_column = source_column;
        }
        // No source means the standard one-field unmapped generated segment.
    }
    output
}

fn encode_vlq(value: i64) -> String {
    let mut encoded = value.unsigned_abs() << 1;
    if value < 0 {
        encoded |= 1;
    }
    let mut output = String::new();

    loop {
        let mut digit = encoded & 0b1_1111;
        encoded >>= 5;
        if encoded > 0 {
            digit |= 0b10_0000;
        }
        output.push(BASE64_VLQ[digit as usize] as char);
        if encoded == 0 {
            break;
        }
    }

    output
}

fn line_mappings(provenance: &[LuaLineProvenance]) -> Vec<LineMapping> {
    provenance
        .iter()
        .map(|line| LineMapping {
            generated_line: line.generated_line,
            source_line: line.source_span.start.line,
        })
        .collect()
}

fn project_relative_path(cwd: &Path, path: &Path) -> String {
    path.strip_prefix(cwd)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn is_source_map_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".lua.map.json"))
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests;
