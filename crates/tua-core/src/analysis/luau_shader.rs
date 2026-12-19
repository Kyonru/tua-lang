//! Source-owned shader metadata for the adopted upstream Luau session.
//! GLSL is parsed by the existing asset model, not by either Lua checker.
//! Native handle identities select these same models for diagnostics and IDE
//! queries; no authored source is executed or reparsed by a legacy engine.
use crate::asset::{AssetIndex, ShaderSource, ShaderUniform};
use crate::completion::context::{completion_context, CompletionContext};
use crate::source_text::SourcePositionIndex;
use crate::{
    Completion, CompletionKind, Definition, DefinitionKind, Hover, SourcePosition, SourceSpan,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::luau_spike::LuauSpan;

pub type LuauShaderAssets = BTreeMap<String, LuauShaderAssetContract>;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauShaderUniformContract {
    pub name: String,
    pub glsl_type: String,
    pub array_len: Option<usize>,
    pub array_suffix: String,
    pub read: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauShaderInlineSite {
    pub module: PathBuf,
    pub span: LuauSpan,
    /// Exact decoded string from the pinned upstream AST, not a guessed
    /// escape interpretation or user-controlled shader filename.
    pub literal: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauShaderAssetContract {
    pub id: String,
    pub uniforms: Option<Vec<LuauShaderUniformContract>>,
    #[serde(default)]
    pub missing_entry_point: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inline_site: Option<LuauShaderInlineSite>,
}

/// Parse-only owned raw-string occurrence from the existing upstream AST
/// require scan. The native constructor's actual magic identity establishes
/// whether any candidate is a real Shader; unrelated strings never enter
/// authored editor/query facts.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauShaderRawLiteral {
    pub literal: String,
    pub span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauShaderLoaderLiteral {
    pub literal: String,
    pub span: LuauSpan,
    pub raw: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauShaderLoaderFact {
    pub assets: Vec<String>,
    pub span: LuauSpan,
    #[serde(default)]
    pub literals: Vec<LuauShaderLoaderLiteral>,
    #[serde(default)]
    pub helper: bool,
    #[serde(default)]
    pub scanner: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauShaderSendFact {
    pub assets: Vec<String>,
    pub name: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub suffix: Option<String>,
    pub span: LuauSpan,
    pub color: bool,
}

/// A plain literal a game sends with `Shader:send`, used to seed preview
/// inputs. Expressions, variables and calls are never evaluated.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum LuauShaderSendLiteral {
    Bool(bool),
    Number(f64),
    Vector(Vec<f64>),
}

impl LuauShaderSendFact {
    /// The value argument after the uniform name when it is one number,
    /// boolean, or table of up to four numbers. Anything else is `None`.
    pub fn literal(&self, source: &str) -> Option<LuauShaderSendLiteral> {
        let mut offset = 0;
        for (index, line) in source.split_inclusive('\n').enumerate() {
            if index == self.span.end.0 as usize {
                offset += self.span.end.1 as usize;
                break;
            }
            offset += line.len();
        }
        let rest = source.get(offset..)?.trim_start().strip_prefix(',')?;
        let (value, rest) = send_literal(rest)?;
        // The literal must be the whole argument.
        matches!(rest.trim_start().chars().next(), Some(')' | ',')).then_some(value)
    }
}

fn send_literal(text: &str) -> Option<(LuauShaderSendLiteral, &str)> {
    let text = text.trim_start();
    for (word, value) in [("true", true), ("false", false)] {
        if let Some(rest) = text.strip_prefix(word) {
            if !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                return Some((LuauShaderSendLiteral::Bool(value), rest));
            }
        }
    }
    if let Some(mut rest) = text.strip_prefix('{') {
        let mut values = Vec::new();
        loop {
            rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix('}') {
                return (!values.is_empty())
                    .then_some((LuauShaderSendLiteral::Vector(values), after));
            }
            let (value, after) = send_number(rest)?;
            values.push(value);
            if values.len() > 4 {
                return None;
            }
            rest = after.trim_start();
            if let Some(after) = rest.strip_prefix([',', ';']) {
                rest = after;
            } else if !rest.starts_with('}') {
                return None;
            }
        }
    }
    let (value, rest) = send_number(text)?;
    Some((LuauShaderSendLiteral::Number(value), rest))
}

fn send_number(text: &str) -> Option<(f64, &str)> {
    let end = text
        .char_indices()
        .find(|&(i, c)| {
            !(c.is_ascii_digit()
                || c == '.'
                || (c == '-' && (i == 0 || text[..i].ends_with(['e', 'E'])))
                || (c == '+' && text[..i].ends_with(['e', 'E']))
                || (matches!(c, 'e' | 'E') && i > 0))
        })
        .map_or(text.len(), |(i, _)| i);
    let value = text[..end].parse::<f64>().ok().filter(|v| v.is_finite())?;
    Some((value, &text[end..]))
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ShaderModel {
    path: PathBuf,
    source: ShaderSource,
    // One original source line origin for each normalized raw GLSL line.
    // A single offset is insufficient for standalone CR or CRLF.
    inline_lines: Option<Vec<SourcePosition>>,
}

impl ShaderModel {
    fn definition(&self, span: SourceSpan) -> Option<Definition> {
        let (path, start, end) = if let Some(lines) = &self.inline_lines {
            let translate = |position: SourcePosition| {
                let origin = lines.get(position.line.checked_sub(1)?)?;
                Some(SourcePosition {
                    line: origin.line,
                    column: origin.column + position.column.checked_sub(1)?,
                })
            };
            (
                self.path.clone(),
                translate(span.start)?,
                translate(span.end)?,
            )
        } else if let Some(map) = &self.source.source_map {
            let start = map.get(span.start.line.checked_sub(1)?)?;
            let end = map.get(span.end.line.checked_sub(1)?)?;
            if start.path != end.path {
                return None;
            }
            (
                start.path.clone(),
                SourcePosition {
                    line: start.line,
                    column: span.start.column,
                },
                SourcePosition {
                    line: end.line,
                    column: span.end.column,
                },
            )
        } else {
            (self.path.clone(), span.start, span.end)
        };
        Some(Definition {
            path,
            span: SourceSpan { start, end },
            kind: DefinitionKind::Asset,
        })
    }
}

/// The wire contracts and full original GLSL source-location model are built
/// together and retained with the same authored project revision.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LuauShaderCatalog {
    pub(crate) wire: LuauShaderAssets,
    models: BTreeMap<String, Arc<ShaderModel>>,
}

pub(crate) struct LuauShaderInlineInput<'a> {
    pub module: &'a Path,
    pub source: &'a str,
    pub literals: &'a [LuauShaderRawLiteral],
}

const MAX_ASSET_CONTRACTS: usize = 1024;
const MAX_UNIFORMS: usize = 16_384;
const MAX_SHADER_BYTES: usize = 16 * 1024 * 1024;

fn normalize_newlines(source: &str) -> String {
    source
        .replace("\r\n", "\n")
        .replace("\n\r", "\n")
        .replace('\r', "\n")
}

fn newline_len(source: &[u8]) -> usize {
    if source.starts_with(b"\r\n") || source.starts_with(b"\n\r") {
        2
    } else if matches!(source.first(), Some(b'\r' | b'\n')) {
        1
    } else {
        0
    }
}

fn looks_like_asset_path(path: &str) -> bool {
    path.contains('/')
        || path.contains('\\')
        || (Path::new(path).extension().is_some() && !path.chars().any(char::is_whitespace))
}

fn inline_model(
    module: &Path,
    source: &str,
    positions: &SourcePositionIndex,
    candidate: &LuauShaderRawLiteral,
) -> Option<ShaderModel> {
    let span = candidate.span.to_source_span(source)?;
    let start = positions.byte(source, span.start)?;
    let end = positions.byte(source, span.end)?;
    let raw = source.get(start..end)?;
    let open = raw.get(1..)?.find('[')? + 2;
    if !raw.starts_with('[') || raw.len() < open * 2 {
        return None;
    }
    let body = raw.get(open..raw.len() - open)?;
    // Match the preexisting literal shader/asset distinction: a bracketed
    // filename is an asset path, not inline GLSL.
    if !body.contains(['\n', '\r', ';', '{', '}']) && looks_like_asset_path(body) {
        return None;
    }
    let leading = newline_len(body.as_bytes());
    let body = body.get(leading..)?;
    let normalized = normalize_newlines(&candidate.literal);
    // Use the actual decoded upstream string for parsing. Only construct a
    // location map where the authored raw body is exactly that source.
    if normalize_newlines(body) != normalized {
        return None;
    }
    let start = start + open + leading;
    let mut lines = vec![positions.position(start)];
    let mut next = 0;
    while next < body.len() {
        let newline = newline_len(&body.as_bytes()[next..]);
        if newline != 0 {
            next += newline;
            lines.push(positions.position(start + next));
        } else {
            next += body[next..].chars().next()?.len_utf8();
        }
    }
    let shader = ShaderSource::from_source(normalized, None)?;
    // A parse-only raw-string candidate is not yet a resolved loader.
    // Keep genuine GLSL declarations/entry points and macro-based GLSL
    // only; arbitrary unrelated raw strings cannot consume the retained
    // contract budget. Actual resolved malformed loader facts are
    // diagnosed separately even if they had no preloaded model.
    let glsl = shader
        .uniforms
        .as_ref()
        .is_some_and(|model| !model.names.is_empty() || model.has_effect || model.has_position)
        || shader.source.lines().any(|line| {
            let line = line.trim_start();
            line.starts_with("#define")
                || line.starts_with("#include")
                || line.starts_with("#pragma")
        });
    if !glsl {
        return None;
    }
    Some(ShaderModel {
        path: module.to_path_buf(),
        source: shader,
        inline_lines: Some(lines),
    })
}

impl LuauShaderCatalog {
    pub(crate) fn build<'a>(
        index: Option<&AssetIndex>,
        excluded_roots: &[PathBuf],
        inline_inputs: impl IntoIterator<Item = LuauShaderInlineInput<'a>>,
    ) -> Result<Self, String> {
        let mut catalog = Self::default();
        let mut bytes = 0usize;
        let mut uniforms = 0usize;
        let mut insert = |key: String,
                          id: String,
                          model: ShaderModel,
                          inline_site: Option<LuauShaderInlineSite>|
         -> Result<(), String> {
            bytes = bytes.saturating_add(model.source.source.len());
            let native = model
                .source
                .uniforms
                .as_ref()
                .filter(|_| model.source.include_error.is_none())
                .map(|model| {
                    model
                        .uniforms
                        .values()
                        .map(|uniform| LuauShaderUniformContract {
                            name: uniform.name.clone(),
                            glsl_type: uniform.glsl_type.clone(),
                            array_len: uniform.array_len,
                            array_suffix: uniform.array_suffix.clone(),
                            read: uniform.read,
                        })
                        .collect::<Vec<_>>()
                });
            uniforms = uniforms.saturating_add(native.as_ref().map_or(0, Vec::len));
            if catalog.wire.len() >= MAX_ASSET_CONTRACTS
                || uniforms > MAX_UNIFORMS
                || bytes > MAX_SHADER_BYTES
            {
                return Err("Shader contract metadata exceeds the retained session bound".into());
            }
            catalog.wire.insert(
                key,
                LuauShaderAssetContract {
                    id: id.clone(),
                    uniforms: native,
                    missing_entry_point: model.source.missing_entry_point(),
                    inline_site,
                },
            );
            catalog.models.entry(id).or_insert_with(|| Arc::new(model));
            Ok(())
        };
        if let Some(index) = index {
            for (relative, path, source) in index.shader_contract_models(excluded_roots) {
                let id = path
                    .to_str()
                    .ok_or_else(|| "Shader asset path is not UTF-8".to_owned())?
                    .to_owned();
                insert(
                    relative,
                    id,
                    ShaderModel {
                        path,
                        source,
                        inline_lines: None,
                    },
                    None,
                )?;
            }
        }
        for input in inline_inputs {
            if input.literals.is_empty() {
                continue;
            }
            let positions = SourcePositionIndex::new(input.source);
            for candidate in input.literals {
                let Some(model) = inline_model(input.module, input.source, &positions, candidate)
                else {
                    continue;
                };
                let id = format!(
                    "@tua-inline/{}/{}/{}",
                    input.module.display(),
                    candidate.span.start.0,
                    candidate.span.start.1
                );
                insert(
                    id.clone(),
                    id,
                    model,
                    Some(LuauShaderInlineSite {
                        module: input.module.to_path_buf(),
                        span: candidate.span,
                        literal: candidate.literal.clone(),
                    }),
                )?;
            }
        }
        Ok(catalog)
    }

    fn send_at<'a>(
        &self,
        source: &str,
        position: SourcePosition,
        sends: &'a [LuauShaderSendFact],
    ) -> Option<&'a LuauShaderSendFact> {
        sends.iter().find(|send| {
            send.span.to_source_span(source).is_some_and(|span| {
                let position = (position.line, position.column);
                (span.start.line, span.start.column) <= position
                    && position <= (span.end.line, span.end.column)
            })
        })
    }

    /// Match the native shader receiver identity, including partially known send names.
    pub fn sends_to(&self, send: &LuauShaderSendFact, path: &Path, name: &str) -> bool {
        send.assets
            .iter()
            .any(|id| self.models.get(id).is_some_and(|m| m.path == path))
            && send.name.as_deref().map_or_else(
                || {
                    name.starts_with(send.prefix.as_deref().unwrap_or_default())
                        && name.ends_with(send.suffix.as_deref().unwrap_or_default())
                },
                |key| key == name,
            )
    }

    fn uniforms<'a>(
        &'a self,
        send: &LuauShaderSendFact,
    ) -> Option<BTreeMap<&'a str, Vec<(&'a ShaderModel, &'a ShaderUniform)>>> {
        let mut result: BTreeMap<&str, Vec<(&ShaderModel, &ShaderUniform)>> = BTreeMap::new();
        for id in &send.assets {
            let model = self.models.get(id)?.as_ref();
            if model.source.include_error.is_some() {
                return None;
            }
            let uniforms = model.source.uniforms.as_ref()?;
            for uniform in uniforms.uniforms.values() {
                let values = result.entry(&uniform.name).or_default();
                if values.first().is_some_and(|(_, previous)| {
                    previous.glsl_type != uniform.glsl_type
                        || previous.array_suffix != uniform.array_suffix
                }) {
                    return None; // inconsistent stages have no proved common contract
                }
                values.push((model, uniform));
            }
        }
        Some(result)
    }

    pub fn source_models_within(
        &self,
        source: &str,
        position: SourcePosition,
        sends: &[LuauShaderSendFact],
        root: &Path,
    ) -> bool {
        self.send_at(source, position, sends).is_some_and(|send| {
            send.assets.iter().all(|id| {
                self.models.get(id).is_some_and(|model| {
                    model.path.starts_with(root)
                        && model.source.source_map.as_ref().is_none_or(|map| {
                            map.iter().all(|location| location.path.starts_with(root))
                        })
                })
            })
        })
    }

    pub fn completions(
        &self,
        source: &str,
        position: SourcePosition,
        sends: &[LuauShaderSendFact],
    ) -> Option<Vec<Completion>> {
        let CompletionContext::StringArgument {
            is_method_call: true,
            active_parameter: 0,
            prefix,
            ..
        } = completion_context(source, position)?
        else {
            return None;
        };
        let send = self.send_at(source, position, sends)?;
        let uniforms = self.uniforms(send)?;
        let mut items = uniforms
            .into_iter()
            .filter(|(name, _)| name.starts_with(&prefix))
            .collect::<Vec<_>>();
        items.sort_by_key(|(name, definitions)| {
            (
                !definitions.iter().any(|(_, uniform)| uniform.read),
                send.color && !matches!(definitions[0].1.glsl_type.as_str(), "vec3" | "vec4"),
                *name,
            )
        });
        Some(
            items
                .into_iter()
                .map(|(name, definitions)| {
                    let uniform = definitions[0].1;
                    let read = definitions.iter().any(|(_, uniform)| uniform.read);
                    let insert = if let Some(suffix) = &send.suffix {
                        name.strip_suffix(suffix)
                            .map(|stem| stem.trim_end_matches(|c: char| c.is_ascii_digit()))
                            .filter(|stem| stem.starts_with(&prefix) && stem.len() < name.len())
                            .unwrap_or(&prefix)
                            .to_owned()
                    } else {
                        name.to_owned()
                    };
                    Completion {
                        label: name.to_owned(),
                        kind: CompletionKind::Value,
                        detail: Some(format!(
                            "{}{}",
                            uniform.detail(),
                            if read { "" } else { " (unread)" }
                        )),
                        documentation: Some(format!(
                            "{}\nExpected Lua value: {}.{}",
                            uniform.declaration,
                            uniform.lua_value(),
                            if uniform.array_suffix.is_empty() {
                                ""
                            } else {
                                " Array elements are sent as separate values."
                            }
                        )),
                        deprecation: None,
                        insert_text: Some(insert),
                        filter_text: None,
                        is_snippet: false,
                        module_path: None,
                        source_module: None,
                        additional_text_edits: Vec::new(),
                    }
                })
                .collect(),
        )
    }

    fn matching<'a>(
        &'a self,
        send: &LuauShaderSendFact,
    ) -> Option<Vec<(&'a ShaderModel, &'a ShaderUniform)>> {
        let uniforms = self.uniforms(send)?;
        Some(
            uniforms
                .into_iter()
                .filter(|(name, _)| {
                    if let Some(exact) = &send.name {
                        *name == exact.as_str()
                    } else if let (Some(prefix), Some(suffix)) = (&send.prefix, &send.suffix) {
                        name.starts_with(prefix)
                            && name.ends_with(suffix)
                            && name.len() > prefix.len() + suffix.len()
                    } else {
                        false
                    }
                })
                .flat_map(|(_, values)| values)
                .collect(),
        )
    }

    pub fn hover(
        &self,
        source: &str,
        position: SourcePosition,
        sends: &[LuauShaderSendFact],
    ) -> Option<Hover> {
        let send = self.send_at(source, position, sends)?;
        let matching = self.matching(send)?;
        if matching.is_empty() {
            return None;
        }
        let contents = matching
            .into_iter()
            .map(|(model, uniform)| {
                let locations = uniform
                    .declarations
                    .iter()
                    .filter_map(|span| model.definition(*span))
                    .map(|definition| {
                        format!(
                            "{}:{}",
                            definition.path.display(),
                            definition.span.start.line
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "```glsl\n{}\n```\n{}\n\nExpected Lua value: {}.{}{}",
                    uniform.declaration,
                    locations,
                    uniform.lua_value(),
                    if uniform.array_suffix.is_empty() {
                        ""
                    } else {
                        " Array elements are sent as separate values."
                    },
                    if uniform.read {
                        ""
                    } else {
                        "\n\nUnread uniform: GLSL may remove it, so LOVE can reject sends to it."
                    }
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n---\n\n");
        Some(Hover {
            is_markdown: true,
            contents,
            span: send.span.to_source_span(source),
            documentation: None,
            context: Vec::new(),
        })
    }

    /// Original file/include text from the captured GLSL model, never a
    /// request-time disk read. Adapters use this to convert scalar columns
    /// to their own protocol coordinate representation.
    pub fn definition_source_line(&self, path: &Path, line: usize) -> Option<&str> {
        for model in self.models.values() {
            if model.inline_lines.is_some() {
                continue; // inline locations belong to the authored Lua VFS
            }
            if let Some(map) = &model.source.source_map {
                if let Some(index) = map
                    .iter()
                    .position(|location| location.path == path && location.line == line)
                {
                    return model.source.source.lines().nth(index);
                }
            } else if model.path == path {
                return model.source.source.lines().nth(line.checked_sub(1)?);
            }
        }
        None
    }

    pub(crate) fn loader_diagnostics(
        &self,
        index: Option<&AssetIndex>,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        source: &str,
        loaders: &[LuauShaderLoaderFact],
    ) -> Vec<crate::Diagnostic> {
        use crate::asset::{validate_asset_with_index, AssetLoaderKind, AssetValidationStatus};
        use crate::{Diagnostic, DiagnosticCode, DiagnosticSeverity};
        let mut diagnostics = Vec::new();
        let roots = workspace.asset_roots();
        for loader in loaders {
            for id in &loader.assets {
                if let Some(error) = self
                    .models
                    .get(id)
                    .and_then(|model| model.source.include_error.as_ref())
                {
                    diagnostics.push(
                        Diagnostic::error(
                            &error.path,
                            error.line,
                            1,
                            format!("shader include error: {}", error.message),
                        )
                        .with_code(DiagnosticCode::ASSET_SHADER_COMPILE),
                    );
                }
            }
            for literal in &loader.literals {
                let Some(span) = literal.span.to_source_span(source) else {
                    continue;
                };
                let text = &literal.literal;
                let shader_code = !loader.helper
                    && !loader.scanner
                    && (text.contains(['\n', '\r', ';', '{', '}']) || !looks_like_asset_path(text));
                if shader_code {
                    // Actual malformed raw source that was not a plausible
                    // GLSL metadata candidate still receives an entrypoint
                    // diagnostic. Known models already have the native rule.
                    if literal.raw
                        && loader.literals.len() == 1
                        && loader.assets.is_empty()
                        && ShaderSource::from_source(normalize_newlines(text), None)
                            .is_some_and(|shader| shader.missing_entry_point())
                    {
                        diagnostics.push(
                            Diagnostic::error(
                                path,
                                span.start.line,
                                span.start.column,
                                "Shader source defines neither effect nor position",
                            )
                            .with_range(
                                span.start.line,
                                span.start.column,
                                span.end.line,
                                span.end.column,
                            )
                            .with_code(DiagnosticCode::ASSET_SHADER_ENTRY_POINT),
                        );
                    }
                    continue;
                }
                let Some(index) = index else {
                    continue;
                }; // no request-time filesystem fallback
                let metadata = validate_asset_with_index(
                    AssetLoaderKind::Shader,
                    text,
                    span,
                    &roots,
                    Some(index),
                );
                if loader.scanner && !Path::new(text).is_absolute() {
                    let literal_path = text.replace('\\', "/");
                    let suggestion = workspace.source_roots().iter().find_map(|root| {
                        let source_name = root.file_name()?.to_str()?;
                        let relative = literal_path.strip_prefix(source_name)?.strip_prefix('/')?;
                        if relative.is_empty() {
                            return None;
                        }
                        let exists = |path: &Path| {
                            path.to_str().is_some_and(|name| {
                                matches!(
                                    validate_asset_with_index(
                                        AssetLoaderKind::Shader,
                                        name,
                                        span,
                                        &roots,
                                        Some(index)
                                    )
                                    .status,
                                    AssetValidationStatus::Valid
                                        | AssetValidationStatus::PathCaseMismatch
                                )
                            })
                        };
                        (!exists(&root.join(&literal_path)) && exists(&root.join(relative)))
                            .then(|| relative.to_owned())
                    });
                    if let Some(suggestion) = suggestion {
                        diagnostics.push(Diagnostic::error(path, span.start.line, span.start.column,
                            format!("ShaderScan path `{text}` exists under the source root but will be `{suggestion}` in the built game; use `{suggestion}` in load_shader"))
                            .with_range(span.start.line, span.start.column, span.end.line, span.end.column)
                            .with_code(DiagnosticCode::ASSET_SHADER_RUNTIME_PATH));
                        continue;
                    }
                }
                let (code, severity, message) = match metadata.status {
                    AssetValidationStatus::Valid | AssetValidationStatus::Unchecked => continue,
                    AssetValidationStatus::Missing => (
                        DiagnosticCode::ASSET_MISSING,
                        DiagnosticSeverity::Error,
                        if text.trim().is_empty() {
                            "shader asset path is empty".into()
                        } else {
                            format!("shader asset not found: {text}")
                        },
                    ),
                    AssetValidationStatus::WrongKind => (
                        DiagnosticCode::ASSET_WRONG_KIND,
                        DiagnosticSeverity::Error,
                        format!("wrong shader asset type for `{text}`"),
                    ),
                    AssetValidationStatus::UnsupportedExtension => (
                        DiagnosticCode::ASSET_UNSUPPORTED_EXTENSION,
                        DiagnosticSeverity::Error,
                        format!(
                            "unsupported shader asset extension for `{text}`; expected one of: {}",
                            AssetLoaderKind::Shader.supported_extensions().join(", ")
                        ),
                    ),
                    AssetValidationStatus::PathCaseMismatch => (
                        DiagnosticCode::ASSET_PATH_CASE,
                        DiagnosticSeverity::Warning,
                        format!(
                            "asset path casing `{text}` does not match the filesystem path `{}`",
                            metadata.canonical_path.unwrap_or_default()
                        ),
                    ),
                };
                diagnostics.push(
                    Diagnostic::new(path, span.start.line, span.start.column, severity, message)
                        .with_range(
                            span.start.line,
                            span.start.column,
                            span.end.line,
                            span.end.column,
                        )
                        .with_code(code),
                );
            }
        }
        diagnostics
    }

    /// Actual resolved constructor facts, not syntax-only raw-string
    /// candidates, authorize inline GLSL validation.
    pub fn inline_validation_requests(
        &self,
        loaders: &[LuauShaderLoaderFact],
        config: &crate::config::ShadersConfig,
    ) -> Result<Vec<crate::shader_validation::ShaderValidationRequest>, String> {
        use crate::shader_validation::{check_request_limits, ShaderValidationRequest};
        if config.validate == crate::config::ShaderValidationMode::Off {
            return Ok(Vec::new());
        }
        let mut requests = Vec::new();
        let ids = loaders
            .iter()
            .flat_map(|loader| loader.assets.iter())
            .collect::<BTreeSet<_>>();
        for id in ids {
            let Some(model) = self.models.get(id) else {
                continue;
            };
            let Some(origin) = model
                .inline_lines
                .as_ref()
                .and_then(|lines| lines.first())
                .copied()
            else {
                continue;
            };
            if model.source.missing_entry_point() {
                continue;
            }
            for target in config.targets.iter().copied().collect::<BTreeSet<_>>() {
                requests.push(ShaderValidationRequest {
                    source_origin: Some(origin),
                    source_map: None,
                    mode: config.validate,
                    target,
                    source: model.source.source.to_string(),
                    asset: crate::ProjectAsset {
                        path: model.path.clone(),
                        relative_path: "<inline shader>".into(),
                        category: crate::AssetCategory::Shader,
                        extension: "glsl".into(),
                        dimensions: None,
                        references: Vec::new(),
                    },
                });
                check_request_limits(&requests)?;
            }
        }
        Ok(requests)
    }

    /// Actual referenced shader files (and included sources) for the
    /// existing development reload dependency map. Inline GLSL is already
    /// part of its authored Lua module, so needs no separate file trigger.
    pub fn referenced_shader_files(&self, loaders: &[LuauShaderLoaderFact]) -> BTreeSet<PathBuf> {
        let mut files = BTreeSet::new();
        for id in loaders.iter().flat_map(|loader| loader.assets.iter()) {
            if let Some(model) = self
                .models
                .get(id)
                .filter(|model| model.inline_lines.is_none())
            {
                files.insert(model.path.clone());
                if let Some(map) = &model.source.source_map {
                    files.extend(map.iter().map(|line| line.path.clone()));
                }
            }
        }
        files
    }

    /// The existing isolated external compiler accepts only the captured
    /// GLSL bytes and source maps, never authored Lua. Both file and inline
    /// requests originate from actually resolved, checked loader sites.
    pub fn validation_requests(
        &self,
        loaders: &[LuauShaderLoaderFact],
        config: &crate::config::ShadersConfig,
    ) -> Result<Vec<crate::shader_validation::ShaderValidationRequest>, String> {
        use crate::shader_validation::{check_request_limits, ShaderValidationRequest};
        let mut requests = self.inline_validation_requests(loaders, config)?;
        if config.validate == crate::config::ShaderValidationMode::Off {
            return Ok(requests);
        }
        let ids = loaders
            .iter()
            .flat_map(|loader| loader.assets.iter())
            .collect::<BTreeSet<_>>();
        for id in ids {
            let Some(model) = self
                .models
                .get(id)
                .filter(|model| model.inline_lines.is_none())
            else {
                continue;
            };
            if model.source.missing_entry_point() || model.source.include_error.is_some() {
                continue;
            }
            let relative_path = self
                .wire
                .iter()
                .find(|(_, record)| &record.id == id && record.inline_site.is_none())
                .map(|(path, _)| path.clone())
                .unwrap_or_else(|| model.path.to_string_lossy().into_owned());
            for target in config.targets.iter().copied().collect::<BTreeSet<_>>() {
                requests.push(ShaderValidationRequest {
                    source_origin: None,
                    source_map: model
                        .source
                        .source_map
                        .as_ref()
                        .map(|map| map.as_ref().clone()),
                    mode: config.validate,
                    target,
                    source: model.source.source.to_string(),
                    asset: crate::ProjectAsset {
                        path: model.path.clone(),
                        relative_path: relative_path.clone(),
                        category: crate::AssetCategory::Shader,
                        extension: model
                            .path
                            .extension()
                            .and_then(|extension| extension.to_str())
                            .unwrap_or("glsl")
                            .to_owned(),
                        dimensions: None,
                        references: Vec::new(),
                    },
                });
                check_request_limits(&requests)?;
            }
        }
        Ok(requests)
    }

    /// Attach exact loader call ranges to file validation, for diagnostics
    /// on both GLSL source and referencing Lua sites.
    pub fn validation_requests_for_module(
        &self,
        path: &Path,
        source: &str,
        loaders: &[LuauShaderLoaderFact],
        config: &crate::config::ShadersConfig,
    ) -> Result<Vec<crate::shader_validation::ShaderValidationRequest>, String> {
        let mut requests = self.validation_requests(loaders, config)?;
        for request in &mut requests {
            if request.source_origin.is_some() {
                continue;
            }
            for loader in loaders.iter().filter(|loader| {
                loader
                    .assets
                    .iter()
                    .any(|id| Path::new(id) == request.asset.path)
            }) {
                if let Some(span) = loader.span.to_source_span(source) {
                    request.asset.references.push(crate::AssetReference {
                        path: path.to_path_buf(),
                        span,
                        loader_kind: crate::AssetLoaderKind::Shader,
                    });
                }
            }
        }
        Ok(requests)
    }

    pub fn definitions(
        &self,
        source: &str,
        position: SourcePosition,
        sends: &[LuauShaderSendFact],
    ) -> Vec<Definition> {
        let Some(send) = self.send_at(source, position, sends) else {
            return Vec::new();
        };
        let Some(matching) = self.matching(send) else {
            return Vec::new();
        };
        let mut seen = BTreeSet::new();
        matching
            .into_iter()
            .flat_map(|(model, uniform)| {
                uniform
                    .declarations
                    .iter()
                    .filter_map(|span| model.definition(*span))
            })
            .filter(|definition| {
                seen.insert((
                    definition.path.clone(),
                    (definition.span.start.line, definition.span.start.column),
                    (definition.span.end.line, definition.span.end.column),
                ))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::luau_spike::LuauBytePosition;
    use super::*;

    #[test]
    fn send_literals_seed_numbers_bools_and_small_vectors_only() {
        let literal = |call: &str| {
            let source = format!("local fx = shader\r\n{call}\r\n");
            let begin = source.find('"').unwrap();
            let end = begin + source[begin + 1..].find('"').unwrap() + 2;
            LuauShaderSendFact {
                assets: Vec::new(),
                name: None,
                prefix: None,
                suffix: None,
                span: span(&source, begin, end),
                color: false,
            }
            .literal(&source)
        };
        use LuauShaderSendLiteral::*;
        assert_eq!(literal(r#"fx:send("time", 0)"#), Some(Number(0.0)));
        assert_eq!(literal(r#"fx:send("speed", -1.5e-1)"#), Some(Number(-0.15)));
        assert_eq!(literal(r#"fx:send("on" , true)"#), Some(Bool(true)));
        assert_eq!(
            literal(r#"fx:send("center", { 0.5, .25; 1 })"#),
            Some(Vector(vec![0.5, 0.25, 1.0]))
        );
        assert_eq!(
            literal(r#"fx:sendColor("tint", {1, 0, 0, 1}, {0, 1, 0, 1})"#),
            Some(Vector(vec![1.0, 0.0, 0.0, 1.0]))
        );
        for call in [
            r#"fx:send("time", t)"#,
            r#"fx:send("time", 1 + t)"#,
            r#"fx:send("time", trueish)"#,
            r#"fx:send("center", {})"#,
            r#"fx:send("center", {x, 1})"#,
            r#"fx:send("matrix", {1, 2, 3, 4, 5})"#,
            r#"fx:send("bad", 1e999)"#,
        ] {
            assert_eq!(literal(call), None, "{call}");
        }
    }

    fn span(source: &str, start: usize, end: usize) -> LuauSpan {
        let positions = SourcePositionIndex::new(source);
        LuauSpan {
            start: LuauBytePosition::from_source_position(source, positions.position(start))
                .unwrap(),
            end: LuauBytePosition::from_source_position(source, positions.position(end)).unwrap(),
        }
    }

    #[test]
    fn adopted_shader_inline_metadata_and_actual_source_mapping() {
        let source = "local fx = love.graphics.newShader([=[\r\nextern number intensity;\r\nvec4 effect() { return vec4(intensity); }\r\n]=])\r\nfx:send(\"intensity\", 1)\r\n";
        let first = source.find("[=[").unwrap();
        let last = source.find("]=]").unwrap() + 3;
        let literal = LuauShaderRawLiteral {
            literal: "extern number intensity;\nvec4 effect() { return vec4(intensity); }\n".into(),
            span: span(source, first, last),
        };
        let module = Path::new("main.luau");
        let catalog = LuauShaderCatalog::build(
            None,
            &[],
            [LuauShaderInlineInput {
                module,
                source,
                literals: &[literal],
            }],
        )
        .unwrap();
        let (id, contract) = catalog.wire.iter().next().unwrap();
        assert_eq!(contract.uniforms.as_ref().unwrap()[0].glsl_type, "number");
        let begin = source.find("\"intensity\"").unwrap();
        let send = LuauShaderSendFact {
            assets: vec![id.clone()],
            name: Some("intensity".into()),
            prefix: None,
            suffix: None,
            span: span(source, begin, begin + "\"intensity\"".len()),
            color: false,
        };
        let sends = [send];
        let cursor = SourcePositionIndex::new(source).position(begin + 4);
        let definitions = catalog.definitions(source, cursor, &sends);
        assert_eq!(definitions.len(), 1);
        assert_eq!(definitions[0].path, module);
        assert_eq!(
            definitions[0].span.start,
            SourcePosition {
                line: 2,
                column: 15
            }
        );
        assert!(catalog
            .hover(source, cursor, &sends)
            .unwrap()
            .contents
            .contains("Expected Lua value: number"));
        assert_eq!(
            catalog.completions(source, cursor, &sends).unwrap()[0].label,
            "intensity"
        );
        let loaders = [LuauShaderLoaderFact {
            assets: vec![id.clone()],
            span: sends[0].span,
            literals: Vec::new(),
            helper: false,
            scanner: false,
        }];
        assert_eq!(
            catalog
                .inline_validation_requests(&loaders, &crate::ShadersConfig::default())
                .unwrap()[0]
                .source_origin,
            Some(SourcePosition { line: 2, column: 1 })
        );
        assert!(catalog
            .inline_validation_requests(&[], &crate::ShadersConfig::default())
            .unwrap()
            .is_empty());
    }

    #[test]
    fn adopted_shader_raw_filename_is_not_inline_glsl() {
        let source = "local fx = love.graphics.newShader([[assets/wave.glsl]])";
        let start = source.find("[[").unwrap();
        let end = source.find("]]").unwrap() + 2;
        let catalog = LuauShaderCatalog::build(
            None,
            &[],
            [LuauShaderInlineInput {
                module: Path::new("main.tua"),
                source,
                literals: &[LuauShaderRawLiteral {
                    literal: "assets/wave.glsl".into(),
                    span: span(source, start, end),
                }],
            }],
        )
        .unwrap();
        assert!(catalog.wire.is_empty());
    }
}
