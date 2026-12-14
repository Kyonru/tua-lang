use std::path::{Path, PathBuf};

use crate::project_model::ProjectModel;
use crate::source_text::{byte_for_column, column_for_byte};
use crate::{SourcePosition, SourceSpan};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModuleLink {
    pub span: SourceSpan,
    pub target: PathBuf,
}

/// Resolves already-extracted literals against a caller-owned project model.
///
/// The model supplies the source and require roots for stock Lua.
pub(crate) fn resolve_module_specifier_literals(
    path: &Path,
    literals: &[ModuleSpecifierLiteral],
    project_model: &ProjectModel,
) -> ResolvedModuleSpecifiers {
    let links = literals
        .iter()
        .filter_map(|literal| {
            let target = project_model.resolve_required_module(path, &literal.module)?;

            Some(ModuleLink {
                span: literal.span,
                target,
            })
        })
        .collect();
    let mut identities = literals
        .iter()
        .map(ModuleSpecifierLiteral::identity)
        .collect::<Vec<_>>();
    identities.sort();
    identities.dedup();

    ResolvedModuleSpecifiers { links, identities }
}

pub(crate) struct ResolvedModuleSpecifiers {
    pub links: Vec<ModuleLink>,
    pub identities: Vec<ModuleSpecifierIdentity>,
}

#[cfg(test)]
pub(crate) fn require_module_at_position(source: &str, position: SourcePosition) -> Option<String> {
    module_specifier_at_position(source, position).map(|literal| literal.module)
}

#[cfg(test)]
pub(crate) fn module_specifier_at_position(
    source: &str,
    position: SourcePosition,
) -> Option<ModuleSpecifierLiteral> {
    module_specifier_literals(source)
        .into_iter()
        .find(|literal| contains_position(literal.span, position))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ModuleSpecifierLiteral {
    pub module: String,
    pub span: SourceSpan,
}

impl ModuleSpecifierLiteral {
    fn identity(&self) -> ModuleSpecifierIdentity {
        ModuleSpecifierIdentity {
            module: self.module.clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ModuleSpecifierIdentity {
    pub module: String,
}

pub(crate) fn module_specifier_identities(source: &str) -> Vec<ModuleSpecifierIdentity> {
    let mut identities = module_specifier_literals(source)
        .into_iter()
        .map(|literal| literal.identity())
        .collect::<Vec<_>>();
    identities.sort();
    identities.dedup();
    identities
}

/// Literal Lua runtime imports, excluding comments, strings and type-only dependencies.
pub fn lua_required_modules(source: &str) -> impl Iterator<Item = String> {
    module_specifier_literals(source)
        .into_iter()
        .map(|literal| literal.module)
}

pub(crate) fn module_specifier_literals(source: &str) -> Vec<ModuleSpecifierLiteral> {
    let mut state = RequireScanState::Code;
    let mut literals = source
        .split('\n')
        .enumerate()
        .flat_map(|(line_index, line)| {
            let line_number = line_index + 1;
            let line = line.strip_suffix('\r').unwrap_or(line);

            module_specifier_literals_on_line(line, line_number, &mut state)
        })
        .collect::<Vec<_>>();
    literals.sort_by_key(|literal| (literal.span.start.line, literal.span.start.column));
    literals.dedup_by_key(|literal| literal.span);
    literals
}

#[cfg(test)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RequireModuleLiteral {
    pub module: String,
    pub span: SourceSpan,
}

#[cfg(test)]
pub(crate) fn require_module_literals(source: &str) -> Vec<RequireModuleLiteral> {
    module_specifier_literals(source)
        .into_iter()
        .map(|literal| RequireModuleLiteral {
            module: literal.module,
            span: literal.span,
        })
        .collect()
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum RequireScanState {
    Code,
    LongString { close: Vec<u8> },
    BlockComment { close: Vec<u8> },
}

fn module_specifier_literals_on_line(
    line: &str,
    line_number: usize,
    state: &mut RequireScanState,
) -> Vec<ModuleSpecifierLiteral> {
    let mut literals = Vec::new();
    let mut index = 0usize;
    let bytes = line.as_bytes();

    while index < line.len() {
        match state {
            RequireScanState::Code => {
                if line[index..].starts_with("--") {
                    if let Some((close, after_open)) = long_bracket_close(line, index + 2) {
                        *state = RequireScanState::BlockComment { close };
                        index = after_open;
                        continue;
                    }

                    break;
                }

                match bytes[index] {
                    b'\'' | b'"' => {
                        index = skip_short_string(line, index, bytes[index]);
                        continue;
                    }
                    b'[' => {
                        if let Some((close, after_open)) = long_bracket_close(line, index) {
                            *state = RequireScanState::LongString { close };
                            index = after_open;
                            continue;
                        }
                    }
                    _ => {}
                }

                if starts_call_name_at(line, index, "require") {
                    if let Some(literal) = module_specifier_literal_after(line, line_number, index)
                    {
                        index = (byte_for_column(line, literal.span.end.column) + 1).max(index + 1);
                        literals.push(literal);
                        continue;
                    }
                }

                index += char_len_at(line, index);
            }
            RequireScanState::LongString { close } | RequireScanState::BlockComment { close } => {
                if let Some(offset) = find_bytes(&bytes[index..], close) {
                    index += offset + close.len();
                    *state = RequireScanState::Code;
                } else {
                    break;
                }
            }
        }
    }

    literals
}

fn module_specifier_literal_after(
    line: &str,
    line_number: usize,
    call_start: usize,
) -> Option<ModuleSpecifierLiteral> {
    let bytes = line.as_bytes();
    let mut index = call_start + "require".len();

    index = skip_spaces(line, index);
    let has_parens = bytes.get(index) == Some(&b'(');
    if has_parens {
        index += 1;
        index = skip_spaces(line, index);
    }

    let quote = *bytes.get(index)?;
    if quote != b'\'' && quote != b'"' {
        return None;
    }

    let module_start = index + 1;
    let quote_end = find_short_string_end(line, index, quote)?;

    let module = String::from_utf8(crate::ast_utils::decode_short_string_runtime_bytes(
        &line.as_bytes()[module_start..quote_end],
    )?)
    .ok()?;
    Some(ModuleSpecifierLiteral {
        module,
        span: SourceSpan {
            start: SourcePosition {
                line: line_number,
                column: column_for_byte(line, module_start),
            },
            end: SourcePosition {
                line: line_number,
                column: column_for_byte(line, quote_end),
            },
        },
    })
}

fn starts_call_name_at(line: &str, index: usize, name: &str) -> bool {
    if !line[index..].starts_with(name) {
        return false;
    }

    let before = index
        .checked_sub(1)
        .and_then(|previous| line.as_bytes().get(previous))
        .copied();
    let after = line.as_bytes().get(index + name.len()).copied();

    !before.is_some_and(is_identifier_byte) && !after.is_some_and(is_identifier_byte)
}

fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn skip_spaces(line: &str, mut index: usize) -> usize {
    while line
        .as_bytes()
        .get(index)
        .is_some_and(u8::is_ascii_whitespace)
    {
        index += 1;
    }

    index
}

fn skip_short_string(line: &str, start: usize, quote: u8) -> usize {
    find_short_string_end(line, start, quote)
        .map(|end| end + 1)
        .unwrap_or(line.len())
}

fn find_short_string_end(line: &str, start: usize, quote: u8) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut index = start + 1;
    let mut escaped = false;

    while index < bytes.len() {
        let byte = bytes[index];

        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == quote {
            return Some(index);
        }

        index += 1;
    }

    None
}

fn long_bracket_close(line: &str, start: usize) -> Option<(Vec<u8>, usize)> {
    let bytes = line.as_bytes();
    if bytes.get(start) != Some(&b'[') {
        return None;
    }

    let mut index = start + 1;
    while bytes.get(index) == Some(&b'=') {
        index += 1;
    }

    if bytes.get(index) != Some(&b'[') {
        return None;
    }

    let mut close = Vec::with_capacity(index - start + 1);
    close.push(b']');
    close.resize(index - start, b'=');
    close.push(b']');

    Some((close, index + 1))
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn char_len_at(line: &str, index: usize) -> usize {
    line[index..]
        .chars()
        .next()
        .map(char::len_utf8)
        .unwrap_or(1)
}

#[cfg(test)]
fn contains_position(span: SourceSpan, position: SourcePosition) -> bool {
    position_key(span.start) <= position_key(position)
        && position_key(position) <= position_key(span.end)
}

#[cfg(test)]
fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_text::position_at;
    use std::fs;
    use std::path::PathBuf;
    use std::process;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn finds_require_module_at_position() {
        let source = r#"local Player = require("player")
local Legacy = require('legacy')
"#;

        assert_eq!(
            require_module_at_position(source, position_at(source, "player")),
            Some("player".to_owned())
        );
        assert_eq!(
            require_module_at_position(source, position_at(source, "legacy")),
            Some("legacy".to_owned())
        );
    }

    #[test]
    fn decodes_escaped_module_paths_like_lua_require() {
        let source = r#"local Player = require("pkg\047player")
"#;
        let literals = module_specifier_literals(source);
        assert_eq!(literals.len(), 1);
        assert_eq!(literals[0].module, "pkg/player");
        assert_eq!(
            require_module_at_position(source, position_at(source, "pkg\\047player")),
            Some("pkg/player".to_owned())
        );
    }

    #[test]
    fn require_literals_ignore_comments_and_strings() {
        let source = r#"-- require("commented")
local text = "require('stringed')"
--[[
require("block_comment")
]]
local long = [[require("long_string")]]
local Player = require("player")
local Legacy = require "legacy"
local First = require("first"); local Second = require("second")
"#;
        let modules = require_module_literals(source)
            .into_iter()
            .map(|literal| literal.module)
            .collect::<Vec<_>>();

        assert_eq!(modules, vec!["player", "legacy", "first", "second"]);
    }

    #[test]
    fn creates_document_links_for_resolved_require_modules() {
        let temp = TempProject::new("module-links");
        let source = r#"local Player = require("player")
local Legacy = require("legacy")
local Nested = require("pkg\047nested")
local Missing = require("missing")
"#;

        temp.write("tua.toml", "source = \"src\"\n");
        temp.write("src/main.lua", source);
        temp.write("src/player.tua", "return {}\n");
        temp.write("src/legacy.lua", "return {}\n");
        temp.write("src/pkg/nested.tua", "return {}\n");

        let model = ProjectModel::load([temp.path.clone()]).unwrap();
        let main = temp.path.join("src/main.lua");
        let links =
            resolve_module_specifier_literals(&main, &module_specifier_literals(source), &model)
                .links;

        assert_eq!(links.len(), 3);
        assert_eq!(links[0].target, temp.path.join("src/player.tua"));
        assert_eq!(links[1].target, temp.path.join("src/legacy.lua"));
        assert_eq!(links[2].target, temp.path.join("src/pkg/nested.tua"));
    }

    #[test]
    fn stock_require_resolution_tracks_changed_targets() {
        let temp = TempProject::new("shared-module-resolution");
        let source = r#"local Player = require("player")
local Shared = require("shared")
local Types = import("./types")
local Missing = require("missing")
"#;
        let main = temp.path.join("src/main.lua");

        temp.write("tua.toml", "source = \"src\"\n");
        temp.write("src/main.lua", source);
        temp.write("src/player.tua", "return {}\n");
        temp.write("src/enemy.tua", "return {}\n");
        temp.write("src/shared/init.lua", "return {}\n");
        temp.write("src/types.d.tua", "export type Id = number\n");

        let project_model = ProjectModel::load([temp.path.clone()]).expect("project model");
        let literals = module_specifier_literals(source);
        let supplied = resolve_module_specifier_literals(&main, &literals, &project_model);
        assert_eq!(
            supplied
                .links
                .iter()
                .map(|link| link.target.clone())
                .collect::<Vec<_>>(),
            vec![
                temp.path.join("src/player.tua"),
                temp.path.join("src/shared/init.lua"),
            ]
        );
        assert_eq!(literals.len(), 3);

        let changed_source = source.replace("require(\"player\")", "require(\"enemy\")");
        let changed = resolve_module_specifier_literals(
            &main,
            &module_specifier_literals(&changed_source),
            &project_model,
        );
        assert_eq!(changed.links[0].target, temp.path.join("src/enemy.tua"));
        assert_eq!(supplied.links[0].target, temp.path.join("src/player.tua"));
        assert_ne!(supplied.identities, changed.identities);
    }

    #[test]
    fn specifier_identity_changes_only_with_module_semantics() {
        let original = r#"local Player = require("player")
local Types = require("types")
"#;
        let shifted_and_reordered = r#"-- an unrelated edit moves both literals
local Types = require("types")

local Player = require("player")
"#;
        let duplicated = r#"local Player = require("player")
local SamePlayer = require("player")
local Types = require("types")
"#;
        let changed_target = original.replace("player", "enemy");
        let changed_import_kind = r#"local Player = require("player")
local Types = import("./types")
"#;

        assert_eq!(
            module_specifier_identities(original),
            module_specifier_identities(shifted_and_reordered)
        );
        assert_eq!(
            module_specifier_identities(original),
            module_specifier_identities(duplicated)
        );
        assert_ne!(
            module_specifier_identities(original),
            module_specifier_identities(&changed_target)
        );
        assert_ne!(
            module_specifier_identities(original),
            module_specifier_identities(changed_import_kind)
        );
    }

    struct TempProject {
        path: PathBuf,
    }

    impl TempProject {
        fn new(name: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system time should be after epoch")
                .as_nanos();
            let path =
                std::env::temp_dir().join(format!("tua-core-{name}-{}-{unique}", process::id()));

            fs::create_dir_all(&path).expect("temp project should be created");

            Self { path }
        }

        fn write(&self, relative: &str, contents: &str) {
            let path = self.path.join(relative);

            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("parent directory should be created");
            }

            fs::write(path, contents).expect("fixture should be written");
        }
    }

    impl Drop for TempProject {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}
