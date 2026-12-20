//! Source-owned projection of Tua's independent dialogue asset language.
//! The dialogue parser and renderer own the authored data; Luau checks an
//! analysis-only module with the real imported registries and node types.
//! No generated analysis source is written to disk or executed.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::dialogue_asset::{self, DialogueSource};
use crate::emit::{LuaEmission, LuaLineProvenance};
use crate::source_text::byte_for_position;
use crate::{Diagnostic, DiagnosticCode, SourceSpan};

use super::luau_spike::LuauProjectionOrigin;

#[derive(Clone, Debug)]
pub(crate) struct DialogueProjection {
    pub document: Arc<DialogueSource>,
    pub analysis_source: Arc<str>,
    pub origins: Arc<Vec<LuauProjectionOrigin>>,
    pub diagnostics: Vec<Diagnostic>,
}

fn authored_range(source: &str, span: SourceSpan) -> Option<Range<usize>> {
    Some(byte_for_position(source, span.start)?..byte_for_position(source, span.end)?)
}

fn append_line(
    text: &mut String,
    origins: &mut Vec<LuauProjectionOrigin>,
    source: &str,
    generated: &str,
    span: SourceSpan,
) -> Result<(), String> {
    let authored = authored_range(source, span)
        .ok_or_else(|| "Dialogue projection has an invalid authored source span".to_owned())?;
    let start = text.len();
    text.push_str(generated);
    text.push('\n');
    origins.push(LuauProjectionOrigin {
        authored,
        generated: start..text.len() - 1,
        documentation: None,
    });
    Ok(())
}

fn internal_error(path: &Path, message: impl Into<String>) -> Vec<Diagnostic> {
    vec![Diagnostic::error(path, 1, 1, message).with_code(DiagnosticCode::DOMAIN_UPSTREAM_LUAU)]
}

pub(crate) fn project_dialogue_source(
    path: &Path,
    source: &str,
) -> Result<DialogueProjection, Vec<Diagnostic>> {
    let document = Arc::new(dialogue_asset::parse_dialogue_source(path, source)?);
    let mut diagnostics = document.reachability_diagnostics(path);
    if document.context.is_some() {
        for text in document_texts(&document) {
            match crate::i18n::dialogue_placeholders(&text.value) {
                Err(message) => diagnostics.push(domain_error(path, text.span, message)),
                Ok(names) => {
                    for name in names {
                        if !document
                            .bindings
                            .iter()
                            .any(|binding| binding.name.value == name)
                        {
                            diagnostics.push(domain_error(
                                path,
                                text.span,
                                format!("dialogue placeholder `{name}` has no binding"),
                            ));
                        }
                    }
                }
            }
        }
    }
    // Render the same validated data that the stock Lua build consumes.
    // Imported module literals remain authored until the shared resolver
    // has qualified canonical runtime identities.
    let emission = crate::emit::emit_dialogue_document_with_reader(
        &document,
        str::to_owned,
        |receiver, field| format!("__tuaCharacterView({receiver}).{field}"),
    );
    let lines = emission.code.lines().collect::<Vec<_>>();
    if lines.len() != emission.provenance.len() {
        return Err(internal_error(
            path,
            "Dialogue data projection provenance differs",
        ));
    }
    let entry = document.sections[0].label.span;
    let mut analysis = String::new();
    let mut origins = Vec::new();
    let mut replaced = false;
    for (line, LuaLineProvenance { source_span, .. }) in lines.into_iter().zip(&emission.provenance)
    {
        if line == "return {" {
            if replaced {
                return Err(internal_error(path, "Multiple dialogue document returns"));
            }
            // Explicit real field types retain the actual imported context/
            // event/action registry identities through module re-exports.
            // The runtime document is still exactly the ordinary data table.
            let mut append = |line: &str, span| {
                append_line(&mut analysis, &mut origins, source, line, span)
                    .map_err(|message| internal_error(path, message))
            };
            if let Some(import) = document.imports.first() {
                let span = import.module.span;
                append("type __TuaCharacterView = { read name: string, read nameKey: string?, read portrait: string?, read font: string? }", span)?;
                append("local function __tuaCharacterView(character: __TuaCharacterView): __TuaCharacterView", span)?;
                append("  return character", span)?;
                append("end", span)?;
            }
            append("type __TuaDialogueDocument = {", entry)?;
            append("  read schemaVersion: number,", entry)?;
            append("  read entry: string,", entry)?;
            if let Some(id) = &document.document_id {
                append("  read documentId: string,", id.span)?;
            }
            if let Some(context) = &document.context {
                append(
                    "  read context: typeof(__tua_context),",
                    context.module.span,
                )?;
                append("  read bindings: { DialogueBinding },", context.module.span)?;
            }
            if let Some(events) = &document.events {
                append("  read events: typeof(__tua_events),", events.module.span)?;
            }
            if let Some(actions) = &document.actions {
                append(
                    "  read actions: typeof(__tua_actions),",
                    actions.module.span,
                )?;
            }
            append("  read nodes: { [string]: DialogueNode },", entry)?;
            append("}", entry)?;
            append("local __tuaDocument: __TuaDialogueDocument = {", entry)?;
            replaced = true;
        } else {
            append_line(&mut analysis, &mut origins, source, line, *source_span)
                .map_err(|message| internal_error(path, message))?;
        }
    }
    if !replaced {
        return Err(internal_error(
            path,
            "Dialogue data projection has no return",
        ));
    }
    append_line(
        &mut analysis,
        &mut origins,
        source,
        "return __tuaDocument",
        entry,
    )
    .map_err(|message| internal_error(path, message))?;
    // A whole-document native type error may enclose several generated
    // lines. Map that only to the real whole authored document; exact
    // field/import diagnostics use their smaller original source spans.
    origins.push(LuauProjectionOrigin {
        authored: 0..source.len(),
        generated: 0..analysis.len(),
        documentation: None,
    });
    Ok(DialogueProjection {
        document,
        analysis_source: Arc::from(analysis),
        origins: Arc::new(origins),
        diagnostics,
    })
}

impl DialogueProjection {
    pub(crate) fn runtime_emission(
        &self,
        path: &Path,
        keys: &BTreeMap<String, String>,
        links: &BTreeMap<String, String>,
        config: &crate::config::DialogueAuthoringConfig,
        project_root: &Path,
    ) -> Result<LuaEmission, Vec<Diagnostic>> {
        for import in self
            .document
            .imports
            .iter()
            .chain(self.document.context.iter())
            .chain(self.document.events.iter())
            .chain(self.document.actions.iter())
        {
            if !keys.contains_key(&import.module.value) {
                let span = import.module.span;
                return Err(vec![Diagnostic::error(
                    path,
                    span.start.line,
                    span.start.column,
                    format!(
                        "Unqualified dialogue runtime import {:?}",
                        import.module.value
                    ),
                )
                .with_range(
                    span.start.line,
                    span.start.column,
                    span.end.line,
                    span.end.column,
                )
                .with_code(DiagnosticCode::LINT_MISSING_REQUIRE)]);
            }
        }
        for route in
            crate::dialogue_asset::preview::DialoguePreview::new(self.document.clone()).routes
        {
            if let Some((id, _)) = route.target.value.split_once('#') {
                if !links.contains_key(id) {
                    return Err(vec![domain_error(
                        path,
                        route.target.span,
                        format!("Unresolved dialogue link `{id}`"),
                    )]);
                }
            }
        }
        let document_key =
            dialogue_asset::typography::document_key(&self.document, path, project_root);
        Ok(crate::emit::dialogue::emit_dialogue_with_typography(
            &self.document,
            |literal| keys[literal].clone(),
            links,
            Some((config, &document_key)),
        ))
    }
}

fn domain_error(path: &Path, span: SourceSpan, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(path, span.start.line, span.start.column, message)
        .with_range(
            span.start.line,
            span.start.column,
            span.end.line,
            span.end.column,
        )
        .with_code(DiagnosticCode::DOMAIN_DIALOGUE)
}

fn document_texts(
    document: &DialogueSource,
) -> impl Iterator<Item = &dialogue_asset::DialogueText> {
    document
        .sections
        .iter()
        .flat_map(|section| &section.lines)
        .flat_map(|line| {
            std::iter::once(&line.text).chain(
                line.choices
                    .iter()
                    .flat_map(|choice| std::iter::once(&choice.text).chain(choice.reason.iter())),
            )
        })
}

/// Project-wide stable source identities. No typed-source solver is involved;
/// all locations are actual authored ID tokens.
pub(crate) fn duplicate_text_ids(
    documents: &BTreeMap<PathBuf, Arc<DialogueSource>>,
) -> Vec<Diagnostic> {
    let mut ids: BTreeMap<(&str, &str), Vec<(&Path, SourceSpan)>> = BTreeMap::new();
    for (path, document) in documents {
        for text in document_texts(document) {
            ids.entry(("text", &text.id.value))
                .or_default()
                .push((path, text.id.span));
        }
        if let Some(id) = &document.document_id {
            ids.entry(("document", &id.value))
                .or_default()
                .push((path, id.span));
        }
    }
    let mut diagnostics = Vec::new();
    for ((kind, id), declarations) in ids {
        if declarations.len() < 2 {
            continue;
        }
        for (path, span) in declarations {
            diagnostics.push(domain_error(
                path,
                span,
                format!("dialogue {kind} ID `{id}` is duplicated across project assets"),
            ));
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::luau_definitions::{generate_project_definitions, project_luau_settings};
    use crate::analysis::luau_project_config::effective_luau_config;
    use crate::analysis::luau_spike::{LuauAnalysisSourceRole, LuauError, LuauStatus};
    use crate::{AnalysisHost, LoadedConfig, ProjectConfig, ProjectLanguage, ProjectWorkspace};

    #[test]
    fn adopted_dialogue_source_preserves_authored_registry_and_runtime_identity() {
        let root = PathBuf::from("fixture/native-dialogue-source");
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            target: "lua51".into(),
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            &root,
            LoadedConfig {
                path: root.join("tua.toml"),
                found: true,
                config: config.clone(),
            },
        );
        let mut host = AnalysisHost::with_config(config.clone());
        host.set_source_roots(workspace.source_roots().iter().cloned());
        host.set_module_path_workspaces([workspace.module_path_workspace()]);
        let main = root.join("src/main.tua");
        let cast = root.join("src/cast.luau");
        let scene = root.join("src/scene.tdialogue");
        let source = "@dialogue 1\r\n@characters Cast \"cast\"\r\n[start]\r\n// @id fixture.hello\r\nCast.Guide: Hello 🧪. (end)\r\n";
        host.set_file(&main, "local scene = require(\"./scene\")\nlocal player = Dialogue.new(scene)\nplayer:start()\nreturn player\n");
        host.set_file(
            &cast,
            "return { Guide = { name = \"Guide\", portrait = \"guide.png\" } }\n",
        );
        host.set_file_with_kind(&scene, source, crate::AnalysisSourceKind::Dialogue);
        let definitions = generate_project_definitions(&config).unwrap();
        let effective = effective_luau_config(
            &workspace,
            &BTreeMap::new(),
            &host.file_paths(),
            &project_luau_settings(&config),
        )
        .unwrap();
        let checked = host
            .luau_project_analysis(&workspace, &main, &[], &definitions, &effective, None)
            .unwrap();
        assert_eq!(checked.analysis.status, LuauStatus::Checked);
        let diagnostics = host.luau_project_semantic_diagnostics(&checked, &workspace);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let document = host
            .luau_project_analysis(&workspace, &scene, &[], &definitions, &effective, None)
            .unwrap();
        assert_eq!(
            document.analysis.entry_role,
            LuauAnalysisSourceRole::DialogueInterface
        );
        assert!(document.analysis.imports.is_empty());
        let edge = document
            .requires
            .iter()
            .find(|require| require.importer == scene)
            .unwrap();
        assert_eq!(edge.module.analysis_path, cast);
        let authored = edge.span.to_source_span(source).unwrap();
        assert_eq!((authored.start.line, authored.start.column), (2, 19));
        let emitted = document.emit_dialogue_module(&scene).unwrap();
        assert_eq!(
            emitted.code,
            crate::emit::emit_dialogue_source(&scene, source)
                .unwrap()
                .code
        );
        assert!(!emitted.code.contains("__TuaDialogueDocument"));

        host.set_file_with_kind(
            &scene,
            "@dialogue 1\n[start]\n// @id x\n: Hello.\n-> reply [target:missing]\n",
            crate::AnalysisSourceKind::Dialogue,
        );
        let rejected =
            host.luau_project_analysis(&workspace, &scene, &[], &definitions, &effective, None);
        assert!(
            matches!(rejected, Err(LuauError::DomainRejected(errors)) if errors.iter().any(|error| error.file == scene))
        );
    }
}
