//! Source roles and analysis-only LuaCATS interfaces. Runtime Lua bytes and
//! canonical package identity never change when their interface is projected.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::module_path_index::ModulePathIndex;
use crate::project_model::LuaVersion;
use crate::vfs::{ModulePathSeparator, VfsSourceVersion};
use crate::{
    ProjectSourceKind, ProjectTypeLibrary, ProjectWorkspace, ResolvedLuauModule, VfsSnapshot,
};

use super::luau_dialogue_source::{self, DialogueProjection};
use super::luau_luacats::{
    luacats_declared_module_key, prepare_luacats_source, project_generated_data,
    project_static_lua_interface_for_target, GeneratedDataAnnotations, LuaCatsDeclarationMapping,
    LuaCatsInput, LuaCatsIssue, LuaCatsProjection, LuauGeneratedDataInsertion,
    PreparedLuaCatsSource,
};
use super::luau_spike::{
    LuauAnalysisSourceOverride, LuauAnalysisSourceRole, LuauError, LuauProjectionOrigin,
};

#[derive(Debug)]
struct CachedMapping {
    version: VfsSourceVersion,
    library: ProjectTypeLibrary,
    mapping: Option<LuaCatsDeclarationMapping>,
}

#[derive(Debug)]
struct CachedInterface {
    version: VfsSourceVersion,
    module: ResolvedLuauModule,
    library: Option<ProjectTypeLibrary>,
    source_override: Option<LuauAnalysisSourceOverride>,
    projection: Option<Arc<LuaCatsProjection>>,
    authored_body: Arc<Vec<LuauGeneratedDataInsertion>>,
}

type CachedDialogueProjection = (
    VfsSourceVersion,
    Result<Arc<DialogueProjection>, Vec<crate::Diagnostic>>,
);

type CachedGeneratedData = (VfsSourceVersion, Arc<Vec<LuauGeneratedDataInsertion>>);

#[derive(Debug, Default)]
pub(super) struct SourceCatalog {
    lua_version: Option<LuaVersion>,
    mappings: BTreeMap<PathBuf, CachedMapping>,
    interfaces: BTreeMap<PathBuf, CachedInterface>,
    dialogues: BTreeMap<PathBuf, CachedDialogueProjection>,
    generated_data: BTreeMap<PathBuf, CachedGeneratedData>,
    dialogue_duplicates: Arc<Vec<crate::Diagnostic>>,
    rejected_lua: BTreeMap<PathBuf, (VfsSourceVersion, Vec<crate::Diagnostic>)>,
    paired_lua_syntax: BTreeMap<PathBuf, (VfsSourceVersion, Vec<crate::Diagnostic>)>,
}

#[derive(Debug)]
pub(super) struct SourcePlan {
    pub paths: Vec<PathBuf>,
    pub declarations: BTreeMap<String, Vec<PathBuf>>,
    pub overrides: Vec<LuauAnalysisSourceOverride>,
    pub projections: BTreeMap<PathBuf, Arc<LuaCatsProjection>>,
    pub dialogues: BTreeMap<PathBuf, Arc<DialogueProjection>>,
    pub dialogue_diagnostics: Vec<crate::Diagnostic>,
    pub dialogue_links: BTreeMap<PathBuf, BTreeMap<String, String>>,
    pub generated_data: GeneratedDataAnnotations,
    pub rejected_dialogues: BTreeMap<PathBuf, Vec<crate::Diagnostic>>,
    pub rejected_lua: BTreeMap<PathBuf, Vec<crate::Diagnostic>>,
    pub recoverable_lua_syntax: BTreeMap<PathBuf, Vec<crate::Diagnostic>>,
    pub paired_lua: BTreeSet<PathBuf>,
}

fn library_for<'a>(workspace: &'a ProjectWorkspace, path: &Path) -> Option<&'a ProjectTypeLibrary> {
    workspace
        .type_libraries()
        .iter()
        .filter(|library| path.starts_with(library.root()))
        .max_by_key(|library| library.root().components().count())
}

fn issue_error(path: &Path, issue: LuaCatsIssue) -> LuauError {
    LuauError::InvalidInput(format!(
        "LuaCATS interface {} is not qualified: {issue:?}",
        path.display()
    ))
}

fn unsupported_lua_interface(
    path: &Path,
    text: &str,
    source: Option<std::ops::Range<usize>>,
    reason: &str,
) -> crate::Diagnostic {
    let diagnostic = crate::Diagnostic::error(
        path,
        1,
        1,
        format!("LuaCATS interface is not qualified: {reason}"),
    )
    .with_code(crate::DiagnosticCode::TYPE_UNPARSED_MODULE);
    if let Some(source) = source.filter(|range| range.start <= range.end && range.end <= text.len())
    {
        let coordinates = crate::source_text::SourcePositionIndex::new(text);
        let start = coordinates.position(source.start);
        let end = coordinates.position(source.end);
        diagnostic.with_range(start.line, start.column, end.line, end.column)
    } else {
        diagnostic
    }
}

fn canonical_key(key: &str, separator: ModulePathSeparator) -> String {
    match separator {
        ModulePathSeparator::Dot => key.replace('/', "."),
        ModulePathSeparator::Slash => key.replace('.', "/"),
    }
}

fn luacats_override(
    path: &Path,
    version: VfsSourceVersion,
    projection: &LuaCatsProjection,
) -> LuauAnalysisSourceOverride {
    LuauAnalysisSourceOverride {
        role: LuauAnalysisSourceRole::LuaCatsInterface,
        module: path.to_path_buf(),
        authored_path: projection.declaration_path.clone(),
        authored_version: version,
        analysis_source: Arc::from(projection.analysis_source.as_str()),
        origins: Arc::new(
            projection
                .origins
                .iter()
                .map(|origin| LuauProjectionOrigin {
                    authored: origin.source.clone(),
                    generated: origin.projected.clone(),
                    documentation: origin.documentation.as_deref().map(Arc::from),
                })
                .collect(),
        ),
        requires: Arc::new(projection.requires.clone()),
    }
}

impl SourceCatalog {
    pub(super) fn paired_runtime_diagnostics(
        &mut self,
        snapshot: &VfsSnapshot,
        path: &Path,
    ) -> Vec<crate::Diagnostic> {
        let Some(file) = snapshot.file(path) else {
            return Vec::new();
        };
        let version = file.version();
        if let Some((prior, diagnostics)) = self.paired_lua_syntax.get(path) {
            if *prior == version {
                return diagnostics.clone();
            }
        }
        // The paired declaration has already supplied the typed interface.
        // Only validate the original stock Lua syntax on a runtime request.
        let diagnostics = crate::parse_raw_lua_source(path, file.source())
            .err()
            .unwrap_or_default();
        self.paired_lua_syntax
            .insert(path.to_path_buf(), (version, diagnostics.clone()));
        diagnostics
    }

    pub(super) fn remember_rejected_lua(
        &mut self,
        path: &Path,
        version: VfsSourceVersion,
        diagnostics: Vec<crate::Diagnostic>,
    ) {
        self.rejected_lua
            .insert(path.to_path_buf(), (version, diagnostics));
    }

    pub fn projection(&self, path: &Path) -> Option<Arc<LuaCatsProjection>> {
        self.interfaces.get(path)?.projection.clone()
    }
    pub fn project_static(
        &mut self,
        snapshot: &VfsSnapshot,
        path: &Path,
        lua_version: LuaVersion,
    ) -> Result<Option<LuauAnalysisSourceOverride>, LuauError> {
        let Some(cached) = self.interfaces.get_mut(path) else {
            return Ok(None);
        };
        if let Some(source_override) = &cached.source_override {
            return Ok(Some(source_override.clone()));
        }
        let Some(source) = snapshot.source(path) else {
            return Ok(None);
        };
        let projection = project_static_lua_interface_for_target(
            LuaCatsInput {
                module: &cached.module,
                declaration_path: path,
                source,
                library: cached.library.as_ref(),
            },
            lua_version,
        )
        .map_err(|issue| match issue {
            LuaCatsIssue::Parse(diagnostics) => LuauError::DomainRejected(diagnostics),
            LuaCatsIssue::Unsupported {
                source: range,
                reason,
                ..
            } if cached.library.is_none() => {
                LuauError::DomainRejected(vec![unsupported_lua_interface(
                    path, source, range, &reason,
                )])
            }
            issue => issue_error(path, issue),
        })?;
        let projection = Arc::new(projection);
        let override_source = luacats_override(path, cached.version, &projection);
        cached.source_override = Some(override_source.clone());
        cached.projection = Some(projection);
        Ok(Some(override_source))
    }

    pub fn prepare(
        &mut self,
        snapshot: &VfsSnapshot,
        workspace: &ProjectWorkspace,
        modules: &ModulePathIndex,
    ) -> Result<SourcePlan, LuauError> {
        let lua_version = workspace.target().lua_version;
        if self.lua_version.replace(lua_version) != Some(lua_version) {
            self.interfaces.clear();
            self.rejected_lua.clear();
        }
        let mut files = Vec::new();
        for file in snapshot.files() {
            let path = file.path();
            if workspace.is_ignored(path)
                || modules
                    .luau_workspace_root(path)
                    .is_some_and(|root| root != workspace.root())
            {
                continue;
            }
            if library_for(workspace, path).is_some() {
                files.push(file);
                continue;
            }
            if !workspace
                .require_roots()
                .iter()
                .any(|root| path.starts_with(root))
            {
                continue;
            }
            if let Some(diagnostic) = workspace.luau_adoption_diagnostic(path) {
                return Err(LuauError::DomainRejected(vec![diagnostic]));
            }
            if matches!(
                workspace.source_classification(path),
                ProjectSourceKind::Typed
                    | ProjectSourceKind::Declaration
                    | ProjectSourceKind::Dialogue
                    | ProjectSourceKind::Lua
            ) {
                files.push(file);
            }
        }
        let active = files
            .iter()
            .map(|file| file.path())
            .collect::<BTreeSet<_>>();
        self.mappings
            .retain(|path, _| active.contains(path.as_path()));
        self.interfaces
            .retain(|path, _| active.contains(path.as_path()));
        self.rejected_lua
            .retain(|path, _| active.contains(path.as_path()));
        self.generated_data
            .retain(|path, _| active.contains(path.as_path()));
        let prior_dialogues = self.dialogues.len();
        self.dialogues.retain(|path, _| {
            active.contains(path.as_path())
                && workspace.source_classification(path) == ProjectSourceKind::Dialogue
        });
        let mut dialogue_changed = self.dialogues.len() != prior_dialogues;
        let mut declarations: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        let mut mapped_keys = BTreeMap::new();
        for file in &files {
            let path = file.path();
            let Some(library) = library_for(workspace, path) else {
                continue;
            };
            let version = file.version();
            if self
                .mappings
                .get(path)
                .is_none_or(|cached| cached.version != version || cached.library != *library)
            {
                let mapping = match luacats_declared_module_key(path, file.source(), library) {
                    Ok(mapping) => Some(mapping),
                    Err(LuaCatsIssue::NoContract) => None,
                    Err(issue) => return Err(issue_error(path, issue)),
                };
                self.mappings.insert(
                    path.to_path_buf(),
                    CachedMapping {
                        version,
                        library: library.clone(),
                        mapping,
                    },
                );
            }
            if let Some(mapping) = self.mappings[path].mapping.as_ref() {
                let key = canonical_key(&mapping.runtime_key, workspace.require_path_separator());
                declarations
                    .entry(key.clone())
                    .or_default()
                    .push(path.to_path_buf());
                mapped_keys.insert(path.to_path_buf(), key);
            }
        }
        for (key, paths) in &declarations {
            if paths.len() > 1 {
                return Err(LuauError::InvalidInput(format!(
                    "Duplicate LuaCATS module identity {key:?}: {}",
                    paths
                        .iter()
                        .map(|path| path.display().to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
        }
        let mut paths = Vec::new();
        let mut overrides = Vec::new();
        let mut projections = BTreeMap::new();
        let mut dialogues = BTreeMap::new();
        let mut rejected_dialogues = BTreeMap::new();
        let mut rejected_lua = BTreeMap::new();
        let mut paired_lua = BTreeSet::new();
        let mut generated_data = BTreeMap::new();
        for file in files {
            let path = file.path();
            let library = library_for(workspace, path);
            let role = workspace.source_classification(path);
            if role == ProjectSourceKind::Typed && library.is_none() {
                let version = file.version();
                if self
                    .generated_data
                    .get(path)
                    .is_none_or(|(prior, _)| *prior != version)
                {
                    let edits = if crate::parser::is_generated_lua_module(file.source()) {
                        project_generated_data(path, file.source()).map_err(
                            |issue| match issue {
                                LuaCatsIssue::Parse(diagnostics) => {
                                    LuauError::DomainRejected(diagnostics)
                                }
                                issue => issue_error(path, issue),
                            },
                        )?
                    } else {
                        Vec::new()
                    };
                    self.generated_data
                        .insert(path.to_path_buf(), (version, Arc::new(edits)));
                }
                let edits = &self.generated_data[path].1;
                if !edits.is_empty() {
                    generated_data.insert(path.to_path_buf(), Arc::clone(edits));
                }
            }
            if role == ProjectSourceKind::Dialogue && library.is_none() {
                let version = file.version();
                if self
                    .dialogues
                    .get(path)
                    .is_none_or(|(prior, _)| *prior != version)
                {
                    let projected =
                        luau_dialogue_source::project_dialogue_source(path, file.source())
                            .map(Arc::new);
                    self.dialogues
                        .insert(path.to_path_buf(), (version, projected));
                    dialogue_changed = true;
                }
                match &self.dialogues[path].1 {
                    Ok(projection) => {
                        paths.push(path.to_path_buf());
                        overrides.push(LuauAnalysisSourceOverride {
                            role: LuauAnalysisSourceRole::DialogueInterface,
                            module: path.to_path_buf(),
                            authored_path: path.to_path_buf(),
                            authored_version: version,
                            analysis_source: projection.analysis_source.clone(),
                            origins: projection.origins.clone(),
                            requires: Arc::default(),
                        });
                        dialogues.insert(path.to_path_buf(), projection.clone());
                    }
                    Err(errors) => {
                        rejected_dialogues.insert(path.to_path_buf(), errors.clone());
                    }
                }
                continue;
            }
            // A declaration library may contain auxiliary type annotations
            // without a module @meta. They are not runtime module candidates.
            // Cross-file auxiliary alias aggregation remains a domain gate.
            let key = if library.is_some() {
                let Some(key) = mapped_keys.get(path) else {
                    continue;
                };
                Some(key.clone())
            } else {
                workspace.module_name_for_path(path)
            };
            if role != ProjectSourceKind::Lua && library.is_none() {
                paths.push(path.to_path_buf());
                continue;
            }
            let Some(key) = key else {
                // A root entry Lua source has no require identity but may
                // still be ordinary compatible source.
                paths.push(path.to_path_buf());
                continue;
            };
            let module = modules
                .resolve_luau_requirement_with_declarations(
                    &workspace.configured_main_source_path(),
                    &key,
                    &workspace.config().extension,
                    workspace.require_path_separator(),
                    None,
                    &declarations,
                )
                .map_err(|error| {
                    LuauError::InvalidInput(format!(
                        "Cannot resolve Lua analysis identity {key:?}: {error:?}"
                    ))
                })?;
            let paired_runtime = module.analysis_path != path;
            if paired_runtime {
                if role == ProjectSourceKind::Lua && library.is_none() {
                    paired_lua.insert(path.to_path_buf());
                }
                // A declaration owns the import contract. An open runtime
                // can contribute separate editor facts for its own code.
                if role != ProjectSourceKind::Lua
                    || library.is_some()
                    || module.runtime_path.as_deref() != Some(path)
                    || !file.is_open()
                    || !self.paired_runtime_diagnostics(snapshot, path).is_empty()
                {
                    continue;
                }
            }
            let version = file.version();
            let output_only =
                library.is_none() && snapshot.options().authored_output_paths.contains(path);
            if let Some((prior, errors)) = self.rejected_lua.get(path) {
                if *prior == version {
                    rejected_lua.insert(path.to_path_buf(), errors.clone());
                    continue;
                }
                self.rejected_lua.remove(path);
            }
            if self.interfaces.get(path).is_none_or(|cached| {
                cached.version != version
                    || cached.module != module
                    || cached.library.as_ref() != library
            }) {
                let (projection, authored_body) = match prepare_luacats_source(
                    LuaCatsInput {
                        module: &module,
                        declaration_path: path,
                        source: file.source(),
                        library,
                    },
                    lua_version,
                ) {
                    Ok(PreparedLuaCatsSource::Interface(projection)) => {
                        let authored_body = Arc::clone(&projection.body_insertions);
                        (Some(projection), authored_body)
                    }
                    Ok(PreparedLuaCatsSource::AuthoredBody(insertions)) => {
                        (None, Arc::new(insertions))
                    }
                    Err(LuaCatsIssue::NoContract) => (None, Arc::default()),
                    Err(_) if paired_runtime => (None, Arc::default()),
                    Err(LuaCatsIssue::Parse(errors)) if library.is_none() => {
                        self.remember_rejected_lua(path, version, errors.clone());
                        rejected_lua.insert(path.to_path_buf(), errors);
                        continue;
                    }
                    Err(LuaCatsIssue::Unsupported { source, reason, .. }) if library.is_none() => {
                        let errors = vec![unsupported_lua_interface(
                            path,
                            file.source(),
                            source,
                            &reason,
                        )];
                        self.remember_rejected_lua(path, version, errors.clone());
                        rejected_lua.insert(path.to_path_buf(), errors);
                        continue;
                    }
                    Err(issue) if output_only => {
                        let errors = vec![crate::Diagnostic::error(
                            path,
                            1,
                            1,
                            issue_error(path, issue).to_string(),
                        )];
                        self.remember_rejected_lua(path, version, errors.clone());
                        rejected_lua.insert(path.to_path_buf(), errors);
                        continue;
                    }
                    Err(issue) => return Err(issue_error(path, issue)),
                };
                let source_override = projection
                    .as_ref()
                    .filter(|_| !paired_runtime)
                    .map(|projection| luacats_override(path, version, projection));
                self.interfaces.insert(
                    path.to_path_buf(),
                    CachedInterface {
                        version,
                        module,
                        library: library.cloned(),
                        source_override,
                        projection,
                        authored_body,
                    },
                );
            }
            paths.push(path.to_path_buf());
            let cached = &self.interfaces[path];
            if !cached.authored_body.is_empty() {
                generated_data.insert(path.to_path_buf(), Arc::clone(&cached.authored_body));
            } else if let Some(source_override) = &cached.source_override {
                overrides.push(source_override.clone());
            }
            if let Some(projection) = cached.projection.as_ref().filter(|_| !paired_runtime) {
                projections.insert(path.to_path_buf(), Arc::clone(projection));
            }
        }
        if dialogue_changed {
            self.dialogue_duplicates = Arc::new(luau_dialogue_source::duplicate_text_ids(
                &dialogues
                    .iter()
                    .map(|(path, projection)| (path.clone(), projection.document.clone()))
                    .collect(),
            ));
        }
        let mut dialogue_diagnostics = self.dialogue_duplicates.as_ref().clone();
        dialogue_diagnostics.extend(rejected_dialogues.values().flatten().cloned());
        dialogue_diagnostics.extend(
            dialogues
                .values()
                .flat_map(|projection| projection.diagnostics.iter().cloned()),
        );
        let project = crate::dialogue_asset::project::DialogueProject::new(
            dialogues
                .iter()
                .map(|(path, projection)| (path.clone(), projection.document.clone()))
                .collect(),
            BTreeMap::new(),
        );
        let mut dialogue_links = BTreeMap::new();
        for path in dialogues.keys() {
            match project.linked_documents(path) {
                Ok(linked) => {
                    let mut keys = BTreeMap::new();
                    for (id, destination) in linked {
                        let resolved = workspace
                            .module_name_for_path(&destination)
                            .and_then(|key| {
                                modules
                                    .resolve_luau_requirement(
                                        path,
                                        &key,
                                        &workspace.config().extension,
                                        workspace.require_path_separator(),
                                    )
                                    .ok()
                            })
                            .filter(|module| module.runtime_path.as_ref() == Some(&destination));
                        if let Some(module) = resolved {
                            keys.insert(id, module.canonical_runtime_key);
                        } else {
                            dialogue_diagnostics.push(crate::Diagnostic::error(path, 1, 1,
                                format!("Cannot resolve canonical runtime module for dialogue `{id}`"))
                                .with_code(crate::DiagnosticCode::DOMAIN_DIALOGUE));
                        }
                    }
                    dialogue_links.insert(path.clone(), keys);
                }
                Err(errors) => dialogue_diagnostics.extend(errors),
            }
        }
        paths.sort();
        self.paired_lua_syntax
            .retain(|path, _| paired_lua.contains(path));
        overrides.sort_by(|left, right| left.module.cmp(&right.module));
        Ok(SourcePlan {
            paths,
            declarations,
            generated_data,
            overrides,
            projections,
            dialogues,
            rejected_dialogues,
            rejected_lua,
            recoverable_lua_syntax: BTreeMap::new(),
            paired_lua,
            dialogue_diagnostics,
            dialogue_links,
        })
    }
}
