use super::*;

static NEXT_ASSET_INDEX_GENERATION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(1);

type StockLuaParse<'a> = (&'a str, Result<Arc<ParsedSource>, Vec<Diagnostic>>);

impl AnalysisHost {
    /// Record a rejected disk input without retaining stale semantic results.
    pub fn set_input_error(&mut self, path: impl AsRef<Path>, message: impl Into<String>) {
        let path = normalize_path(path.as_ref());
        self.remove_file(&path);
        self.input_errors.insert(
            path.clone(),
            Diagnostic::error(&path, 1, 1, message).with_code(crate::DiagnosticCode::CONFIG_IO),
        );
    }

    fn admit_source(&mut self, path: &Path, bytes: usize) -> bool {
        use crate::input_limits::{MAX_PROJECT_FILES, MAX_PROJECT_SOURCE_BYTES, MAX_SOURCE_BYTES};
        let path = normalize_path(path);
        let previous = self.input_sizes.get(&path).copied().unwrap_or(0);
        // Keep the larger disk/overlay footprint until removal: an open
        // overlay may coexist with a different saved source in the VFS.
        let retained = previous.max(bytes);
        let total = self.input_sizes.values().sum::<usize>() - previous + retained;
        let message = if bytes > MAX_SOURCE_BYTES {
            Some("source exceeds 8 MiB input limit")
        } else if total > MAX_PROJECT_SOURCE_BYTES {
            Some("project exceeds 128 MiB aggregate source input limit")
        } else if !self.input_sizes.contains_key(&path)
            && self.input_sizes.len() >= MAX_PROJECT_FILES
        {
            Some("project exceeds 20000 source file limit")
        } else {
            None
        };
        if let Some(message) = message {
            self.set_input_error(path, message);
            return false;
        }
        self.input_sizes.insert(path.clone(), retained);
        if self.input_errors.remove(&path).is_some() {
            self.bump_revision();
        }
        true
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_config(config: ProjectConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn config(&self) -> &ProjectConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: ProjectConfig) {
        if self.config == config {
            return;
        }

        self.config = config;
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    /// Use the owning workspace's settings for source facts and fast editor
    /// diagnostics when one LSP session contains nested or multiple projects.
    pub fn set_workspace_configs(&mut self, configs: Vec<(PathBuf, ProjectConfig)>) {
        if self.workspace_configs == configs {
            return;
        }
        self.workspace_configs = configs;
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    fn config_for_path(&self, path: &Path) -> &ProjectConfig {
        super::config_for_path(&self.config, &self.workspace_configs, path)
    }

    pub fn set_require_path_separator(&mut self, separator: ModulePathSeparator) {
        if self.require_path_separator == separator {
            return;
        }

        self.require_path_separator = separator;
        self.bump_module_path_revision();
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    pub fn set_type_libraries(&mut self, libraries: impl IntoIterator<Item = ProjectTypeLibrary>) {
        let libraries = libraries.into_iter().collect::<Vec<_>>();

        if self.type_libraries == libraries {
            return;
        }

        self.type_libraries = libraries;
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    pub fn set_module_path_workspaces(
        &mut self,
        workspaces: impl IntoIterator<Item = ProjectModuleWorkspace>,
    ) {
        let mut workspaces = workspaces.into_iter().collect::<Vec<_>>();

        workspaces.sort_by(|left, right| left.root().cmp(right.root()));
        workspaces.dedup();
        if self.module_path_workspaces == workspaces {
            return;
        }

        self.module_path_workspaces = workspaces;
        self.bump_module_path_revision();
        self.bump_revision();
    }

    pub fn set_indexed_module_paths(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        let paths = paths
            .into_iter()
            .map(normalize_path)
            .collect::<BTreeSet<_>>();

        if self.indexed_module_paths == paths {
            return;
        }

        self.indexed_module_paths = paths;
        self.bump_module_path_revision();
        self.bump_revision();
    }

    pub fn add_indexed_module_path(&mut self, path: impl Into<PathBuf>) {
        if self
            .indexed_module_paths
            .insert(normalize_path(path.into()))
        {
            self.bump_module_path_revision();
            self.bump_revision();
        }
    }

    pub fn source_roots(&self) -> &[PathBuf] {
        &self.vfs.options().source_roots
    }

    pub fn set_source_roots(&mut self, roots: impl IntoIterator<Item = PathBuf>) {
        let roots = roots.into_iter().map(normalize_path).collect::<Vec<_>>();

        if self.vfs.options().source_roots == roots {
            return;
        }

        self.vfs.set_source_roots(roots);
        self.bump_module_path_revision();
        self.asset_index = None;
        self.asset_index_generation =
            NEXT_ASSET_INDEX_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    pub fn set_output_roots(&mut self, roots: impl IntoIterator<Item = PathBuf>) {
        let roots = roots.into_iter().map(normalize_path).collect::<Vec<_>>();

        if self.vfs.options().output_roots == roots {
            return;
        }

        self.vfs.set_output_roots(roots);
        self.bump_module_path_revision();
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    pub fn set_authored_output_paths(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        let paths = paths
            .into_iter()
            .map(normalize_path)
            .collect::<BTreeSet<_>>();
        if self.vfs.options().authored_output_paths == paths {
            return;
        }
        self.vfs.set_authored_output_paths(paths);
        self.bump_module_path_revision();
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    pub fn is_authored_output_path(&self, path: &Path) -> bool {
        self.vfs.options().authored_output_paths.contains(path)
    }

    pub fn set_authored_output_path(&mut self, path: &Path, admitted: bool) {
        let path = normalize_path(path);
        if self.is_authored_output_path(&path) == admitted {
            return;
        }
        let mut paths = self.vfs.options().authored_output_paths.clone();
        if admitted {
            paths.insert(path);
        } else {
            paths.remove(&path);
        }
        self.set_authored_output_paths(paths);
    }

    pub fn asset_roots(&self) -> &[PathBuf] {
        &self.asset_roots
    }

    pub fn set_completion_adaptive_stats(&mut self, stats: CompletionAdaptiveStats) {
        if self.completion_adaptive_stats == stats {
            return;
        }

        self.completion_adaptive_stats = stats;
        self.bump_revision();
    }

    pub fn set_completion_sequence_ranking(&mut self, config: CompletionSequenceRankingConfig) {
        if self.completion_sequence_ranking == config {
            return;
        }

        self.completion_sequence_ranking = config;
        self.bump_revision();
    }

    /// Enables capture of the compact scope facts used by the optional
    /// statistical inline source. Keeping this explicit preserves a zero-work
    /// default path: ordinary analysis never extracts or stores these facts.
    pub fn set_inline_statistical_enabled(&mut self, enabled: bool) {
        if self.inline_statistical_enabled == enabled {
            return;
        }
        self.inline_statistical_enabled = enabled;
        if !enabled {
            Arc::make_mut(self.inline_statistical_scopes.get_mut()).clear();
        }
    }

    /// Select whether background corpus builds retain exact line-retrieval
    /// tables. `None` is the core/test default for backwards compatibility;
    /// the LSP always sets the explicit workspace configuration.
    pub fn set_inline_project_enabled(&mut self, enabled: bool) {
        self.project_pattern_exact_enabled = Some(enabled);
    }

    #[cfg(test)]
    pub(crate) fn retained_statistical_scope_files(&self) -> usize {
        self.inline_statistical_scopes.borrow().len()
    }

    #[cfg(any(test, feature = "test-fixture"))]
    pub(crate) fn forget_inline_statistical_scope(&self, path: impl AsRef<Path>) {
        Arc::make_mut(&mut self.inline_statistical_scopes.borrow_mut())
            .remove(&normalize_path(path.as_ref()));
    }

    #[cfg(test)]
    pub(crate) fn statistical_scope_storage_ptr(&self) -> *const () {
        Arc::as_ptr(&self.inline_statistical_scopes.borrow()).cast()
    }

    pub fn replace_completion_adaptive_file_observations(
        &mut self,
        file_scope_hash: u64,
        source: &str,
        now_epoch: u64,
    ) {
        self.completion_adaptive_stats.replace_file_observations(
            file_scope_hash,
            source,
            now_epoch,
        );
        self.bump_revision();
    }

    pub fn remove_completion_adaptive_file_observations(&mut self, file_scope_hash: u64) {
        self.completion_adaptive_stats
            .remove_file_observations(file_scope_hash);
        self.bump_revision();
    }

    pub fn record_luau_completion_observations(
        &mut self,
        workspace_root: &Path,
        path: &Path,
        source: &str,
        now: u64,
    ) -> Option<CompletionAdaptiveStats> {
        let path = normalize_path(path);
        let cached = self.vfs.source_version(&path).and_then(|version| {
            if self.vfs.source(&path)? != source {
                return None;
            }
            self.luau_projects
                .try_lock()
                .ok()?
                .get(workspace_root)?
                .cached_authored_member_uses(&path, version)
        });
        let uses = cached.or_else(|| {
            super::luau_spike::scan_adaptive_member_uses(source)
                .ok()
                .flatten()
        })?;
        let file_scope_hash = CompletionAdaptiveStats::file_scope_hash(&path);
        let observations =
            CompletionAdaptiveStats::from_authored_member_uses(file_scope_hash, &uses, now);
        self.completion_adaptive_stats.replace_file_statistics(
            file_scope_hash,
            observations.clone(),
            now,
        );
        self.bump_revision();
        Some(observations)
    }

    pub fn reset_completion_adaptive_stats(&mut self) {
        if self.completion_adaptive_stats == CompletionAdaptiveStats::default() {
            return;
        }

        self.completion_adaptive_stats = CompletionAdaptiveStats::default();
        self.bump_revision();
    }

    pub fn set_asset_roots(&mut self, roots: impl IntoIterator<Item = PathBuf>) {
        let roots = roots.into_iter().map(normalize_path).collect::<Vec<_>>();

        if self.asset_roots == roots {
            return;
        }

        self.asset_roots = roots;
        self.asset_index = None;
        self.asset_index_generation =
            NEXT_ASSET_INDEX_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    /// Update an editor shader overlay without parsing GLSL as Tua or reading disk on queries.
    pub fn set_shader_source_overlay(&mut self, path: impl AsRef<Path>, source: Option<String>) {
        let path = normalize_path(path.as_ref());
        if let Some(source) = source.as_ref() {
            self.shader_overlays.insert(path.clone(), source.clone());
        } else {
            self.shader_overlays.remove(&path);
        }
        if let Some(index) = &mut self.asset_index {
            index.update_shader_overlays(&self.shader_overlays, Some(&path));
        }
        self.asset_index_generation =
            NEXT_ASSET_INDEX_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.cache.borrow_mut().invalidate_all();
        self.bump_revision();
    }

    pub fn refresh_asset_index_from_disk(&mut self) {
        let roots = if self.asset_roots.is_empty() {
            self.source_roots()
        } else {
            &self.asset_roots
        };
        let mut index =
            asset::AssetIndex::from_roots_with_previous(roots, self.asset_index.as_ref());
        index.update_shader_overlays(&self.shader_overlays, None);

        if self.asset_index.as_ref() == Some(&index) {
            return;
        }

        self.asset_index = Some(index);
        self.asset_index_generation =
            NEXT_ASSET_INDEX_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.cache.borrow_mut().invalidate_all();
        self.bump_revision();
    }

    /// Prepare compiler requests for authored stock Lua shader loaders.
    /// This accepts LuaJIT bodies and paired LuaCATS modules directly.
    pub fn stock_lua_shader_validation_requests(
        &self,
        workspace: &crate::ProjectWorkspace,
        owns: impl Fn(&Path) -> bool,
    ) -> Result<Vec<crate::shader_validation::ShaderValidationRequest>, String> {
        let Some(index) = self.asset_index.as_ref() else {
            return Ok(Vec::new());
        };
        let snapshot = self.vfs.snapshot();
        let mut cache = self
            .stock_lua_loaders
            .lock()
            .map_err(|_| "stock Lua loader cache lock poisoned")?;
        crate::shader_validation::stock_lua_shader_requests(
            workspace, index, &mut cache, &snapshot, owns,
        )
    }

    /// Stock Lua loader dependencies remain available when validation is off.
    pub fn stock_lua_shader_file_references(
        &self,
        workspace: &crate::ProjectWorkspace,
    ) -> Result<BTreeMap<PathBuf, Vec<crate::asset::AssetReference>>, String> {
        let Some(index) = self.asset_index.as_ref() else {
            return Ok(BTreeMap::new());
        };
        let snapshot = self.vfs.snapshot();
        let mut cache = self
            .stock_lua_loaders
            .lock()
            .map_err(|_| "stock Lua loader cache lock poisoned")?;
        crate::shader_validation::collect_stock_lua_shader_references(
            workspace,
            index,
            &mut cache,
            &snapshot,
            |_| true,
            |_, _| Ok(()),
        )
    }

    /// Syntax validation for authored Lua sources when a command has no
    /// typed or Dialogue entry to drive the retained project check.
    pub fn stock_lua_syntax_diagnostics(
        &self,
        workspace: &crate::ProjectWorkspace,
    ) -> Vec<Diagnostic> {
        let snapshot = self.vfs.snapshot();
        snapshot
            .files()
            .filter(|file| {
                let path = file.path();
                file.kind() == crate::VfsSourceKind::Lua
                    && workspace.source_classification(path) == crate::ProjectSourceKind::Lua
                    && !workspace.is_type_library_path(path)
                    && !snapshot.options().authored_output_paths.contains(path)
            })
            .filter_map(|file| {
                self.stock_lua_parse(file.path())
                    .and_then(|(_, parsed)| parsed.err())
            })
            .flatten()
            .collect()
    }

    /// Source captured with the currently admitted shader or include overlay.
    pub fn shader_validation_source(&self, path: &Path) -> Option<&str> {
        self.shader_overlays
            .get(path)
            .map(String::as_str)
            .or_else(|| self.asset_index.as_ref()?.captured_shader_source(path))
    }

    /// Resolve the bounded set of runtime modules whose packaging depends on
    /// authored stock Lua imports. Use the same admitted path index and stock
    /// literal scanner as native tooling, with no Lua execution or type check.
    pub fn stock_lua_required_targets(
        &self,
        workspace: &crate::ProjectWorkspace,
        candidates: &BTreeSet<PathBuf>,
    ) -> BTreeSet<PathBuf> {
        let vfs = self.vfs.snapshot();
        let modules = self.module_path_index(&vfs);
        let mut required = BTreeSet::new();
        for file in vfs.files().filter(|file| {
            file.kind() == crate::VfsSourceKind::Lua
                && !workspace.is_type_library_path(file.path())
                && !candidates.contains(file.path())
                && file.source().contains("require")
        }) {
            for literal in crate::module_link::lua_required_modules(file.source()) {
                let Ok(module) = modules.resolve_luau_requirement(
                    file.path(),
                    &literal,
                    &workspace.config().extension,
                    self.require_path_separator,
                ) else {
                    continue;
                };
                if let Some(path) = module.runtime_path.filter(|path| candidates.contains(path)) {
                    required.insert(path);
                }
            }
            if required.len() == candidates.len() {
                break;
            }
        }
        required
    }

    pub fn set_ignored_paths(&mut self, patterns: impl IntoIterator<Item = String>) {
        let patterns = patterns.into_iter().collect::<Vec<_>>();

        if self.vfs.options().ignored_paths == patterns {
            return;
        }

        self.vfs.set_ignored_paths(patterns);
        self.bump_module_path_revision();
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    pub fn builtin_catalogs(&self) -> &BuiltinCatalogs {
        &self.builtin_catalogs
    }

    pub fn set_builtin_catalogs(&mut self, catalogs: BuiltinCatalogs) {
        if self.builtin_catalogs == catalogs {
            return;
        }

        self.builtin_catalogs = catalogs;
        self.invalidate_all_analysis();
        self.bump_revision();
    }

    pub fn set_file(&mut self, path: impl Into<PathBuf>, source: impl Into<String>) {
        let path = path.into();
        let kind = infer_source_kind(&path, self.config_for_path(&path));

        self.set_file_with_kind(path, source, kind);
    }

    pub fn set_file_with_kind(
        &mut self,
        path: impl Into<PathBuf>,
        source: impl Into<String>,
        kind: AnalysisSourceKind,
    ) {
        let _ = self.update_file_with_kind(path, source, kind);
    }

    /// Updates a file and reports whether cached importers were invalidated.
    #[must_use]
    pub fn update_file_with_kind(
        &mut self,
        path: impl Into<PathBuf>,
        source: impl Into<String>,
        kind: AnalysisSourceKind,
    ) -> bool {
        let path = path.into();
        let source = source.into();
        if !self.admit_source(&path, source.len()) {
            return true;
        }
        let vfs_kind = vfs_source_kind(kind);
        let had_module_path = self.has_module_path(&path);

        if self.vfs.disk_file_matches(&path, &source, vfs_kind) {
            return false;
        }

        if self.config_for_path(&path).language == crate::ProjectLanguage::Luau {
            // The native semantic session consumes VFS source versions and
            // resolves its own upstream dependency invalidation. Do not run
            // the legacy parser/export comparison on an opted-in edit.
            self.vfs.set_disk_file(&path, source, vfs_kind);
            if had_module_path != self.has_module_path(&path) {
                self.bump_module_path_revision();
            }
            self.bump_revision();
            return true;
        }

        let config = self.config_for_path(&path);
        let invalidated_dependents = self
            .cache
            .borrow_mut()
            .invalidate_changed_file(&path, &source, kind, config);
        self.vfs.set_disk_file(&path, source, vfs_kind);
        if had_module_path != self.has_module_path(&path) {
            self.bump_module_path_revision();
        }
        self.bump_revision();

        invalidated_dependents
    }

    pub fn remove_file(&mut self, path: impl AsRef<Path>) {
        let path = normalize_path(path.as_ref());
        self.input_sizes.remove(&path);
        self.input_errors.remove(&path);
        let had_module_path = self.has_module_path(&path);
        self.indexed_module_paths.remove(&path);
        self.cache.borrow_mut().invalidate_file(path.as_ref(), true);
        Arc::make_mut(self.inline_statistical_scopes.get_mut()).remove(&path);
        self.vfs.remove_file(&path);
        if had_module_path != self.has_module_path(&path) {
            self.bump_module_path_revision();
        }
        self.bump_revision();
    }

    pub fn invalidate_file_analysis(&mut self, path: impl AsRef<Path>) {
        self.cache
            .borrow_mut()
            .invalidate_file(path.as_ref(), false);
        self.bump_revision();
    }

    pub fn open_document(&mut self, path: impl Into<PathBuf>, source: impl Into<String>) {
        let path = path.into();
        let kind = infer_source_kind(&path, self.config_for_path(&path));

        self.open_document_with_kind(path, source, kind);
    }

    pub fn open_document_with_kind(
        &mut self,
        path: impl Into<PathBuf>,
        source: impl Into<String>,
        kind: AnalysisSourceKind,
    ) {
        let path = path.into();
        let source = source.into();
        if !self.admit_source(&path, source.len()) {
            return;
        }
        let vfs_kind = vfs_source_kind(kind);
        let had_module_path = self.has_module_path(&path);

        if self.vfs.open_file_matches(&path, &source, vfs_kind) {
            return;
        }

        if self.config_for_path(&path).language == crate::ProjectLanguage::Luau {
            self.vfs.open_file(&path, source, vfs_kind);
            if had_module_path != self.has_module_path(&path) {
                self.bump_module_path_revision();
            }
            self.bump_revision();
            return;
        }

        // Opening an indexed file changes overlay ownership, not its semantics.
        if self.vfs.source(&path) == Some(source.as_str()) && self.vfs.kind(&path) == Some(vfs_kind)
        {
            self.vfs.open_file(&path, source, vfs_kind);
            self.bump_revision();
            return;
        }
        let config = self.config_for_path(&path);
        self.cache
            .borrow_mut()
            .invalidate_changed_file(&path, &source, kind, config);
        self.vfs.open_file(&path, source, vfs_kind);
        if had_module_path != self.has_module_path(&path) {
            self.bump_module_path_revision();
        }
        self.bump_revision();
    }

    pub fn update_open_document(&mut self, path: impl Into<PathBuf>, source: impl Into<String>) {
        self.open_document(path, source);
    }

    pub fn close_document(&mut self, path: impl AsRef<Path>) {
        let path = normalize_path(path.as_ref());
        let had_module_path = self.has_module_path(&path);
        let previous_version = self.vfs.source_version(&path);
        self.vfs.close_file(&path);
        if self.vfs.source_version(&path) == previous_version {
            self.bump_revision();
            return;
        }
        self.cache.borrow_mut().invalidate_file(path.as_ref(), true);
        // Closing an overlay can reveal a different disk source. Do not let
        // request-side facts captured from the former open document survive
        // until the background warmer reaches the newly visible source.
        Arc::make_mut(self.inline_statistical_scopes.get_mut()).remove(&path);
        if had_module_path != self.has_module_path(&path) {
            self.bump_module_path_revision();
        }
        self.bump_revision();
    }

    /// Preview static module-reference edits against a hypothetical relocated
    /// module index. The checked project and VFS revision must still be current;
    /// this method cannot run project code or apply edits.
    pub fn luau_file_rename_edits(
        &self,
        workspace: &crate::ProjectWorkspace,
        analysis: &super::luau_project::LuauProjectAnalysis,
        pairs: &[(PathBuf, PathBuf)],
        config_sources: &BTreeMap<PathBuf, String>,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<Vec<crate::TextEdit>, super::luau_spike::LuauError> {
        use super::luau_spike::{LuauError, LuauStatus};
        let vfs = self.vfs.snapshot();
        if !analysis.analysis.stamp.matches(self.revision, &vfs) {
            return Err(LuauError::Stale {
                revision: analysis.analysis.revision(),
                accepted_revision: self.revision,
            });
        }
        if analysis.analysis.status != LuauStatus::Checked
            || analysis.analysis.project_global_writes.contains("require")
            || analysis.analysis.project_global_writes.contains("_G")
        {
            return Err(LuauError::InvalidInput(
                "Module move requires a qualified stock loader and current native source graph"
                    .into(),
            ));
        }
        let modules = self.module_path_index(&vfs);
        let mut projects = self
            .luau_projects
            .lock()
            .map_err(|_| LuauError::Transport("Luau project session lock poisoned".into()))?;
        projects
            .get_mut(workspace.root())
            .ok_or_else(|| LuauError::InvalidInput("Missing current module move project".into()))?
            .file_rename_edits(
                self.revision,
                &vfs,
                workspace,
                &modules,
                pairs,
                config_sources,
                cancellation,
            )
    }

    pub(super) fn luau_module_graph_paths(
        &self,
        workspace: &crate::ProjectWorkspace,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<Vec<PathBuf>, super::luau_spike::LuauError> {
        use super::luau_spike::LuauError;
        let vfs = self.luau_vfs_snapshot()?;
        let modules = self.module_path_index(&vfs);
        self.luau_projects
            .lock()
            .map_err(|_| LuauError::Transport("Luau project session lock poisoned".into()))?
            .entry(workspace.root().to_path_buf())
            .or_default()
            .module_graph_paths(self.revision, &vfs, workspace, &modules, cancellation)
    }

    /// Parse-only workspace symbol facts from the same retained source
    /// scans as upstream require discovery, with no legacy semantic warm.
    pub fn luau_workspace_symbols(
        &self,
        workspace: &crate::ProjectWorkspace,
        query: &str,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<Vec<crate::WorkspaceSymbol>, super::luau_spike::LuauError> {
        use super::luau_spike::LuauError;
        let vfs = self.vfs.snapshot();
        let modules = self.module_path_index(&vfs);
        let mut projects = self
            .luau_projects
            .lock()
            .map_err(|_| LuauError::Transport("Luau project session lock poisoned".into()))?;
        projects
            .entry(workspace.root().to_path_buf())
            .or_default()
            .workspace_symbols(
                self.revision,
                &vfs,
                workspace,
                &modules,
                query,
                cancellation,
            )
    }

    /// Module creation previews from the current retained require resolution.
    pub fn luau_missing_require_actions(
        &self,
        workspace: &crate::ProjectWorkspace,
        analysis: &super::luau_project::LuauProjectAnalysis,
        selection: crate::SourceSpan,
        diagnostics: &[crate::Diagnostic],
    ) -> Result<Vec<crate::CodeAction>, super::luau_spike::LuauError> {
        if !diagnostics.iter().any(|diagnostic| {
            diagnostic.file == analysis.analysis.entry
                && diagnostic.code == Some(crate::DiagnosticCode::LINT_MISSING_REQUIRE)
        }) {
            return Ok(Vec::new());
        }
        let snapshot = self.luau_vfs_snapshot()?;
        if !analysis.analysis.stamp.matches(self.revision, &snapshot) {
            return Err(super::luau_spike::LuauError::Stale {
                revision: analysis.analysis.revision(),
                accepted_revision: self.revision,
            });
        }
        Ok(analysis.missing_require_actions(workspace, &snapshot, selection, diagnostics))
    }

    /// Additional quick fixes for an actual missing type diagnostic. The
    /// parse-only export candidate index and explicit native contract check
    /// share the retained project session; only checked export/return TypeId
    /// identity can authorize a standard erased import.
    #[allow(clippy::too_many_arguments)]
    pub fn luau_type_import_actions(
        &self,
        workspace: &crate::ProjectWorkspace,
        analysis: &super::luau_project::LuauProjectAnalysis,
        selection: crate::SourceSpan,
        diagnostics: &[crate::Diagnostic],
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<Vec<crate::CodeAction>, super::luau_spike::LuauError> {
        use super::luau_project::type_imports;
        use super::luau_spike::{LuauError, LuauQueryDetails, LuauStatus};
        let path = &analysis.analysis.entry;
        let vfs = self.vfs.snapshot();
        if !analysis.analysis.stamp.matches(self.revision, &vfs) {
            return Err(LuauError::Stale {
                revision: analysis.analysis.revision(),
                accepted_revision: self.revision,
            });
        }
        if analysis.analysis.status != LuauStatus::Checked
            || !workspace.source_classification(path).is_typed()
        {
            return Ok(Vec::new());
        }
        let source = vfs
            .source(path)
            .ok_or_else(|| LuauError::InvalidInput("Missing authored type import source".into()))?;
        let missing = analysis
            .analysis
            .queries
            .iter()
            .find_map(|query| match query.details.as_ref() {
                Some(LuauQueryDetails::CodeActions {
                    missing_types,
                    omission: None,
                    ..
                }) => Some(missing_types),
                _ => None,
            })
            .into_iter()
            .flatten()
            .filter(|fact| fact.applies(path, source, selection, diagnostics))
            .collect::<Vec<_>>();
        if missing.is_empty() {
            return Ok(Vec::new());
        }
        let names = missing
            .iter()
            .map(|fact| fact.name.clone())
            .collect::<std::collections::BTreeSet<_>>();
        let (targets, contracts) = self.qualify_luau_type_imports(
            workspace,
            path,
            &vfs,
            type_imports::ImportSelection::TypeNames(&names),
            definitions,
            config,
            cancellation,
        )?;
        Ok(type_imports::compose(
            path,
            source,
            &missing,
            &targets.candidates,
            &contracts,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn luau_type_import_completions(
        &self,
        workspace: &crate::ProjectWorkspace,
        analysis: &super::luau_project::LuauProjectAnalysis,
        context: &super::luau_spike::LuauTypeImportCompletionContext,
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<(Vec<crate::Completion>, bool), super::luau_spike::LuauError> {
        use super::luau_project::type_imports;
        use super::luau_spike::{LuauError, LuauStatus};
        let path = &analysis.analysis.entry;
        let vfs = self.vfs.snapshot();
        if !analysis.analysis.stamp.matches(self.revision, &vfs) {
            return Err(LuauError::Stale {
                revision: analysis.analysis.revision(),
                accepted_revision: self.revision,
            });
        }
        if analysis.analysis.status != LuauStatus::Checked
            || !workspace.source_classification(path).is_typed()
        {
            return Ok((Vec::new(), false));
        }
        let source = vfs.source(path).ok_or_else(|| {
            LuauError::InvalidInput("Missing authored type completion source".into())
        })?;
        let (targets, contracts) = self.qualify_luau_type_imports(
            workspace,
            path,
            &vfs,
            type_imports::ImportSelection::TypePrefix(&context.prefix),
            definitions,
            config,
            cancellation,
        )?;
        Ok((
            type_imports::completions(path, source, context, &targets.candidates, &contracts),
            targets.incomplete || context.existing_incomplete,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn luau_value_import_completions(
        &self,
        workspace: &crate::ProjectWorkspace,
        analysis: &super::luau_project::LuauProjectAnalysis,
        context: &super::luau_spike::LuauValueImportCompletionContext,
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<(Vec<crate::Completion>, bool), super::luau_spike::LuauError> {
        use super::luau_project::type_imports;
        use super::luau_spike::{LuauError, LuauQueryDetails, LuauStatus};
        let path = &analysis.analysis.entry;
        let vfs = self.vfs.snapshot();
        if !analysis.analysis.stamp.matches(self.revision, &vfs) {
            return Err(LuauError::Stale {
                revision: analysis.analysis.revision(),
                accepted_revision: self.revision,
            });
        }
        if analysis.analysis.status != LuauStatus::Checked {
            return Ok((Vec::new(), false));
        }
        if !workspace.source_classification(path).is_typed() {
            return Ok((context.completions().collect(), context.existing_incomplete));
        }
        let source = vfs.source(path).ok_or_else(|| {
            LuauError::InvalidInput("Missing authored value completion source".into())
        })?;
        let (targets, details) = self.qualify_luau_imports(
            workspace,
            path,
            &vfs,
            type_imports::ImportSelection::ValuePrefix(&context.prefix),
            definitions,
            config,
            cancellation,
        )?;
        let (contracts, incomplete) = match details {
            Some(LuauQueryDetails::ValueImports {
                contracts,
                incomplete,
            }) => (contracts, incomplete),
            None => (Vec::new(), false),
            _ => return Err(LuauError::Transport("Missing checked value imports".into())),
        };
        Ok((
            type_imports::value_completions(path, source, context, &targets.candidates, &contracts),
            targets.incomplete || incomplete || context.existing_incomplete,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn qualify_luau_type_imports(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        vfs: &VfsSnapshot,
        selection: super::luau_project::type_imports::ImportSelection<'_>,
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<
        (
            super::luau_project::type_imports::ImportTargets,
            Vec<super::luau_spike::LuauImportCandidate>,
        ),
        super::luau_spike::LuauError,
    > {
        use super::luau_spike::{LuauError, LuauQueryDetails};
        let (targets, details) = self.qualify_luau_imports(
            workspace,
            path,
            vfs,
            selection,
            definitions,
            config,
            cancellation,
        )?;
        let contracts = match details {
            Some(LuauQueryDetails::TypeImports { contracts }) => contracts,
            None => Vec::new(),
            _ => return Err(LuauError::Transport("Missing checked type imports".into())),
        };
        Ok((targets, contracts))
    }

    #[allow(clippy::too_many_arguments)]
    fn qualify_luau_imports(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        vfs: &VfsSnapshot,
        selection: super::luau_project::type_imports::ImportSelection<'_>,
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<
        (
            super::luau_project::type_imports::ImportTargets,
            Option<super::luau_spike::LuauQueryDetails>,
        ),
        super::luau_spike::LuauError,
    > {
        use super::luau_project::type_imports::ImportSelection;
        use super::luau_spike::{
            LuauEditorOperation, LuauEditorOptions, LuauError, LuauQuery, LuauStatus,
        };
        let modules = self.module_path_index(vfs);
        let targets = {
            let mut projects = self
                .luau_projects
                .lock()
                .map_err(|_| LuauError::Transport("Luau project session lock poisoned".into()))?;
            projects
                .get_mut(workspace.root())
                .ok_or_else(|| {
                    LuauError::InvalidInput("Missing current import project session".into())
                })?
                .import_targets(
                    self.revision,
                    vfs,
                    workspace,
                    &modules,
                    path,
                    selection,
                    cancellation,
                )?
        };
        if targets.candidates.is_empty() {
            return Ok((targets, None));
        }
        let operation = if matches!(selection, ImportSelection::ValuePrefix(_)) {
            LuauEditorOperation::ValueImports
        } else {
            LuauEditorOperation::TypeImports
        };
        let result = self.luau_editor_analysis(
            workspace,
            path,
            &[LuauQuery {
                id: "import-contracts".into(),
                position: crate::SourcePosition { line: 1, column: 1 },
                complete: false,
                operation: Some(operation),
                options: Some(LuauEditorOptions {
                    import_candidates: targets
                        .candidates
                        .iter()
                        .map(|target| target.candidate.clone())
                        .collect(),
                    ..Default::default()
                }),
            }],
            definitions,
            config,
            cancellation,
        )?;
        if result.analysis.status != LuauStatus::Checked {
            return Err(LuauError::Transport(format!(
                "Native import contracts are unqualified: {:?}",
                result.analysis.status
            )));
        }
        let details = result
            .analysis
            .queries
            .into_iter()
            .next()
            .and_then(|query| query.details)
            .ok_or_else(|| LuauError::Transport("Missing checked import contracts".into()))?;
        Ok((targets, Some(details)))
    }

    /// Project-wide upstream semantic query, with one retained session per
    /// configured workspace. The caller supplies trusted generated catalog
    /// definitions and effective project settings, never legacy type facts.
    pub fn luau_project_analysis(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        queries: &[super::luau_spike::LuauQuery],
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<super::luau_project::LuauProjectAnalysis, super::luau_spike::LuauError> {
        self.luau_project_analysis_impl(
            workspace,
            path,
            queries,
            definitions,
            config,
            cancellation,
            false,
            true,
        )
    }

    /// Editor recovery is still the same retained upstream Frontend. It
    /// admits upstream parser recovery ASTs after the nonexecution/target
    /// preflight; compiler/build requests retain the strict legality gate.
    pub fn luau_editor_analysis(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        queries: &[super::luau_spike::LuauQuery],
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<super::luau_project::LuauProjectAnalysis, super::luau_spike::LuauError> {
        self.luau_project_analysis_impl(
            workspace,
            path,
            queries,
            definitions,
            config,
            cancellation,
            true,
            true,
        )
    }

    /// Narrow read-only cursor/document facts without the entry-wide
    /// usage and import/erasure inventory. Domain capture, diagnostics,
    /// source mapping and actual upstream queries are unchanged.
    pub fn luau_editor_cursor_analysis(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        queries: &[super::luau_spike::LuauQuery],
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<super::luau_project::LuauProjectAnalysis, super::luau_spike::LuauError> {
        self.luau_project_analysis_impl(
            workspace,
            path,
            queries,
            definitions,
            config,
            cancellation,
            true,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)] // Explicit immutable shared snapshot inputs and query policy.
    fn luau_project_analysis_impl(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        queries: &[super::luau_spike::LuauQuery],
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
        allow_incomplete: bool,
        include_usage_facts: bool,
    ) -> Result<super::luau_project::LuauProjectAnalysis, super::luau_spike::LuauError> {
        use super::luau_project::ProjectRequest;
        use super::luau_spike::LuauError;
        let vfs = self.luau_vfs_snapshot()?;
        let modules = self.module_path_index(&vfs);
        let mut projects = self
            .luau_projects
            .lock()
            .map_err(|_| LuauError::Transport("Luau project session lock poisoned".to_owned()))?;
        let mut analysis = projects
            .entry(workspace.root().to_path_buf())
            .or_default()
            .analyze(
                ProjectRequest {
                    revision: self.revision,
                    module_path_revision: self.module_path_revision,
                    snapshot: &vfs,
                    modules: &modules,
                    workspace,
                    asset_index: self.asset_index.as_ref(),
                    asset_index_generation: self.asset_index_generation,
                    entry: path,
                    queries,
                    definitions,
                    config,
                    jit: &self.config_for_path(path).jit,
                    completion_sequence_ranking: &self.completion_sequence_ranking,
                    completion_adaptive_stats: &self.completion_adaptive_stats,
                    allow_incomplete,
                    include_usage_facts,
                },
                cancellation,
            )?;
        drop(projects);
        if allow_incomplete
            && workspace.source_classification(path) == crate::ProjectSourceKind::Lua
            && analysis.analysis.status == super::luau_spike::LuauStatus::Checked
        {
            use super::luau_spike::LuauEditorOperation::Definition;
            for query in queries
                .iter()
                .filter(|query| query.operation == Some(Definition))
            {
                let Some(details) =
                    self.stock_lua_annotation_query(path, query.position, Definition, None)
                else {
                    continue;
                };
                if let Some(result) = analysis
                    .analysis
                    .queries
                    .iter_mut()
                    .find(|result| result.id == query.id)
                {
                    result.details = Some(details);
                }
            }
        }
        Ok(analysis)
    }

    fn luau_vfs_snapshot(&self) -> Result<Arc<VfsSnapshot>, super::luau_spike::LuauError> {
        use super::luau_spike::LuauError;
        let versions = self.vfs.source_identity();
        let mut cache = self
            .luau_vfs_snapshot
            .lock()
            .map_err(|_| LuauError::Transport("Luau VFS snapshot cache lock poisoned".into()))?;
        if let Some((_, snapshot)) = cache.as_ref().filter(|(revision, snapshot)| {
            *revision == self.revision
                && Arc::ptr_eq(snapshot.source_identity(), &versions)
                && snapshot.options() == self.vfs.options()
        }) {
            return Ok(Arc::clone(snapshot));
        }
        let snapshot = Arc::new(self.vfs.snapshot());
        // An older detached request must never displace a newer host cache.
        if cache
            .as_ref()
            .is_none_or(|(revision, _)| *revision <= self.revision)
        {
            *cache = Some((self.revision, Arc::clone(&snapshot)));
        }
        Ok(snapshot)
    }

    /// Read-only health from actual completed native requests. No parsing,
    /// type-checking or legacy semantic warm-up is triggered by this call.
    pub fn luau_session_health(
        &self,
    ) -> Result<
        Option<BTreeMap<PathBuf, super::luau_project::LuauSessionHealth>>,
        super::luau_spike::LuauError,
    > {
        use std::sync::TryLockError;
        let projects = match self.luau_projects.try_lock() {
            Ok(projects) => projects,
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Poisoned(_)) => {
                return Err(super::luau_spike::LuauError::Transport(
                    "Luau project session lock poisoned".into(),
                ))
            }
        };
        Ok(Some(
            projects
                .iter()
                .filter_map(|(root, session)| {
                    session
                        .health()
                        .map(|health| (root.clone(), health.clone()))
                })
                .collect(),
        ))
    }

    /// Resolve actual authored DSL header modules using the same cached
    /// project module index and retained upstream Frontend. Incomplete
    /// dialogue buffers use only their valid recovery imports; no synthetic
    /// document is constructed and no legacy semantic snapshot is involved.
    pub fn luau_dialogue_editor_facts(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        position: Option<crate::SourcePosition>,
        definitions: &str,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<super::luau_dialogue_contracts::LuauDialogueEditorFacts, super::luau_spike::LuauError>
    {
        use super::luau_dialogue_contracts::LuauDialogueEditorFacts;
        use super::luau_spike::{
            LuauEditorOperation, LuauError, LuauQuery, LuauQueryDetails, LuauStatus,
        };
        use crate::dialogue_asset;
        let vfs = self.vfs.snapshot();
        let text = vfs
            .source(path)
            .ok_or_else(|| LuauError::InvalidInput("Missing authored Dialogue source".into()))?;
        let imports = dialogue_asset::character_imports(text);
        if imports.len() > 128 {
            return Err(LuauError::InvalidInput(
                "Dialogue header import count exceeds its static bound".into(),
            ));
        }
        let selected = position.and_then(|position| {
            if let Some(target) = dialogue_asset::expressions::target_at(path, text, position) {
                return Some(target.import.alias.value);
            }
            if let Some((token, _)) = dialogue_asset::speaker_token(text, position, false) {
                if let Some((alias, _)) = token.split_once('.') {
                    return Some(alias.to_owned());
                }
            }
            if dialogue_asset::contracts::token_at(text, position).is_some() {
                let action = text
                    .lines()
                    .nth(position.line.saturating_sub(1))
                    .is_some_and(|line| line.trim_start().starts_with("@action"));
                return Some(if action { "__actions" } else { "__events" }.into());
            }
            if dialogue_asset::paths::token_at(text, position, true).is_some()
                || dialogue_asset::placeholders::name_at(text, position).is_some()
            {
                return Some("__context".into());
            }
            None
        });
        let modules = self.module_path_index(&vfs);
        let mut result = LuauDialogueEditorFacts::default();
        if position
            .is_some_and(|position| dialogue_asset::voice::cue_at(text, position, true).is_some())
        {
            let mut projects = self
                .luau_projects
                .lock()
                .map_err(|_| LuauError::Transport("Luau project session lock poisoned".into()))?;
            result.voice_cues = projects
                .entry(workspace.root().to_path_buf())
                .or_default()
                .dialogue_voice_facts(self.revision, &vfs, workspace, &modules)?;
        }

        let mut counts = std::collections::BTreeMap::new();
        for import in &imports {
            *counts.entry(import.alias.value.as_str()).or_insert(0usize) += 1;
        }
        for import in &imports {
            if counts[import.alias.value.as_str()] != 1 {
                continue;
            }
            let Ok(target) = modules.resolve_luau_requirement(
                path,
                &import.module.value,
                &workspace.config().extension,
                workspace.require_path_separator(),
            ) else {
                continue;
            };
            let alias = &import.alias.value;
            result
                .imports
                .insert(alias.clone(), target.analysis_path.clone());
            // Cursor operations only need the selected actual module. A
            // source-only label/voice/rich query needs no upstream check.
            if position.is_some() && selected.as_ref() != Some(alias) {
                continue;
            }
            let query = LuauQuery {
                id: "dialogue-registry".into(),
                position: crate::SourcePosition { line: 1, column: 1 },
                complete: false,
                operation: Some(LuauEditorOperation::DialogueRegistry),
                options: None,
            };
            let analysis = self.luau_editor_analysis(
                workspace,
                &target.analysis_path,
                &[query],
                definitions,
                config,
                cancellation,
            )?;
            if analysis.analysis.status != LuauStatus::Checked {
                return Err(LuauError::InvalidInput(
                    "Dialogue imported registry analysis did not complete".into(),
                ));
            }
            let Some(LuauQueryDetails::DialogueRegistry { facts }) = analysis
                .analysis
                .queries
                .first()
                .and_then(|query| query.details.as_ref())
            else {
                return Err(LuauError::Transport(
                    "missing checked Dialogue registry facts".into(),
                ));
            };
            let mut facts = facts.clone();
            if matches!(alias.as_str(), "__context" | "__events" | "__actions") {
                // A wrong-kind recovery import must never publish another
                // registry's names as if its authored directive declared them.
                let kind = alias.trim_start_matches("__");
                facts.origins.retain(|actual, _| actual == kind);
                if kind != "context" {
                    facts.context_fields.clear();
                }
                if kind != "events" {
                    facts.events.clear();
                }
                if kind != "actions" {
                    facts.actions.clear();
                }
                result
                    .contracts
                    .merge(facts)
                    .map_err(LuauError::InvalidInput)?;
            } else {
                result
                    .characters
                    .insert(alias.clone(), std::mem::take(&mut facts.characters));
            }
        }
        Ok(result)
    }

    pub fn luau_project_semantic_diagnostics(
        &self,
        analysis: &super::luau_project::LuauProjectAnalysis,
        workspace: &crate::ProjectWorkspace,
    ) -> Vec<crate::Diagnostic> {
        let snapshot = self.vfs.snapshot();
        if !analysis.analysis.stamp.matches(self.revision, &snapshot) {
            return vec![crate::Diagnostic::error(
                workspace.config_path(),
                1,
                1,
                "Stale Luau analysis result was discarded",
            )
            .with_code(crate::DiagnosticCode::CONFIG_PARSE)];
        }
        let mut diagnostics = analysis.diagnostics(&snapshot, workspace.config_path());
        diagnostics.extend(self.adopted_asset_diagnostics(analysis, workspace));
        diagnostics.extend(self.adopted_sprite_diagnostics(analysis, workspace));
        if let Some(source) = snapshot.source(&analysis.analysis.entry) {
            diagnostics.extend(analysis.shader_catalog.loader_diagnostics(
                self.asset_index.as_ref(),
                workspace,
                &analysis.analysis.entry,
                source,
                &analysis.analysis.shader_loaders,
            ));
        }
        super::luau_diagnostic_policy::apply_project_policy(
            analysis,
            &snapshot,
            &workspace.config().diagnostics,
            diagnostics,
        )
    }

    /// Standard Luau and hard stock-runtime qualification have a shared
    /// source owner. Build uses semantic diagnostics plus its emitted plan,
    /// avoiding a second extraction just to check target requirements.
    pub fn luau_project_diagnostics(
        &self,
        analysis: &super::luau_project::LuauProjectAnalysis,
        workspace: &crate::ProjectWorkspace,
    ) -> Vec<crate::Diagnostic> {
        use super::luau_spike::{LuauDiagnosticOrigin, LuauStatus};
        let mut diagnostics = self.luau_project_semantic_diagnostics(analysis, workspace);
        let path = &analysis.analysis.entry;
        if analysis.analysis.status == LuauStatus::Checked
            && analysis
                .analysis
                .stamp
                .matches(self.revision, &self.vfs.snapshot())
            && workspace.source_classification(path)
                == crate::project_model::ProjectSourceKind::Typed
            && !analysis.analysis.diagnostics.iter().any(|item| {
                item.module == *path
                    && matches!(
                        item.origin,
                        LuauDiagnosticOrigin::Syntax
                            | LuauDiagnosticOrigin::Compiler
                            | LuauDiagnosticOrigin::Target
                    )
            })
        {
            if let Some(source) = self.source_text(path) {
                diagnostics.extend(crate::emit::adopted::luau_target_diagnostics(
                    path, source, workspace, analysis,
                ));
            }
        }
        diagnostics
    }

    pub(crate) fn detached_clone_for_ephemeral_analysis(&self) -> Self {
        let mut detached = self.clone();
        {
            detached.luau_projects = Arc::new(Mutex::new(Default::default()));
            detached.luau_vfs_snapshot = Arc::new(Mutex::new(None));
        }
        // Keep the VFS clone intact: its source-version allocator is shared by
        // one VFS lineage, so coordinator and ephemeral edits cannot assign
        // the same version to different effective sources.
        detached.module_path_index_cache = Arc::new(Mutex::new(None));
        detached
    }

    pub fn file_paths(&self) -> Vec<PathBuf> {
        self.vfs.paths().into_iter().collect()
    }

    pub fn warm_file(&self, path: impl AsRef<Path>, priority: AnalysisWarmPriority) -> bool {
        let span = match priority {
            AnalysisWarmPriority::High => "analysis.warm.file.high",
            AnalysisWarmPriority::Low => "analysis.warm.file.low",
        };
        let _profile = profile::span_for_path(span, path.as_ref());

        let path = normalize_path(path.as_ref());
        let Some(file) = self.current_analysis_file(&path) else {
            return false;
        };
        // A snapshot hit may bypass this worker's private cache. Warm results
        // must own a per-file cache entry for the coordinator's adoption path.
        {
            let mut cache = self.cache.borrow_mut();
            if cache
                .files
                .get(&path)
                .is_none_or(|cached| cached.file.source != file.source || cached.kind != file.kind)
            {
                cache.update_dependencies(&path, &file);
                cache.files.insert(
                    path.clone(),
                    CachedAnalysisFile {
                        kind: file.kind,
                        file: file.clone(),
                    },
                );
            }
        }
        self.publish_inline_statistical_scope(&path, &file);
        true
    }

    pub fn adopt_warmed_file(&mut self, warmed: &AnalysisHost, path: impl AsRef<Path>) -> bool {
        if self.revision != warmed.revision
            || self.config != warmed.config
            || self.require_path_separator != warmed.require_path_separator
            || self.module_path_workspaces != warmed.module_path_workspaces
            || self.indexed_module_paths != warmed.indexed_module_paths
            || self.asset_roots != warmed.asset_roots
            || self.builtin_catalogs != warmed.builtin_catalogs
            || self.vfs.options() != warmed.vfs.options()
            || self.inline_statistical_enabled != warmed.inline_statistical_enabled
        {
            return false;
        }

        let path = normalize_path(path.as_ref());
        let Some(source) = self.vfs.source(&path) else {
            return false;
        };
        let Some(kind) = self.vfs.kind(&path) else {
            return false;
        };
        let (cached, parsed_files) = {
            let cache = warmed.cache.borrow();
            let Some(cached) = cache.files.get(&path).cloned() else {
                return false;
            };
            let parsed_files = cache
                .parsed_files
                .iter()
                .filter(|(key, _)| key.path == path)
                .map(|(key, parsed)| (key.clone(), parsed.clone()))
                .collect::<Vec<_>>();

            (cached, parsed_files)
        };

        if cached.file.source != source
            || vfs_source_kind(cached.kind) != kind
            || warmed.vfs.source(&path) != Some(source)
            || warmed.vfs.kind(&path) != Some(kind)
        {
            return false;
        }

        let parsed = cached.file.parsed.is_ok();
        {
            let mut cache = self.cache.borrow_mut();
            cache.update_dependencies(&path, &cached.file);
            cache.files.insert(path.clone(), cached);
            cache.parsed_files.extend(parsed_files);
        }

        // Invalid edits keep the previous valid facts. The warmed worker
        // publishes new facts only for a valid current source, so adoption can
        // copy immutable/Arc-backed values without walking a ScopeMap on the
        // coordinator thread or mutating the shared last-good semantic cache.
        if self.inline_statistical_enabled && parsed {
            if let Some(scope) = warmed
                .inline_statistical_scopes
                .borrow()
                .get(&path)
                .cloned()
            {
                insert_statistical_scope(
                    Arc::make_mut(&mut self.inline_statistical_scopes.borrow_mut()),
                    path,
                    scope,
                );
            }
        }

        true
    }

    pub fn warm_related_paths(&self, path: impl AsRef<Path>) -> Vec<PathBuf> {
        let path = normalize_path(path.as_ref());
        let cache = self.cache.borrow();
        let mut related = cache
            .dependencies
            .get(&path)
            .into_iter()
            .flatten()
            .chain(cache.importers.get(&path).into_iter().flatten())
            .cloned()
            .collect::<BTreeSet<_>>();

        related.remove(&path);
        related.into_iter().collect()
    }

    pub fn cache_stats(&self) -> AnalysisCacheStats {
        let mut stats = self.cache.borrow().stats.clone();
        stats.inline_completion_requests = self
            .inline_completion_stats
            .requests
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_skipped_oversized = self
            .inline_completion_stats
            .skipped_oversized
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_cache_peek_hits = self
            .inline_completion_stats
            .cache_peek_hits
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_cache_peek_misses = self
            .inline_completion_stats
            .cache_peek_misses
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_validation_attempts = self
            .inline_completion_stats
            .validation_attempts
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_candidate_parses = self
            .inline_completion_stats
            .candidate_parses
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_baseline_parses = self
            .inline_completion_stats
            .baseline_parses
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_edited_parse_sufficient = self
            .inline_completion_stats
            .edited_parse_sufficient
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_candidates_returned = self
            .inline_completion_stats
            .candidates_returned
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_returned_after_zero_parses = self
            .inline_completion_stats
            .returned_after_zero_parses
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_returned_after_one_parse = self
            .inline_completion_stats
            .returned_after_one_parse
            .load(std::sync::atomic::Ordering::Relaxed);
        stats.inline_returned_after_two_parses = self
            .inline_completion_stats
            .returned_after_two_parses
            .load(std::sync::atomic::Ordering::Relaxed);
        let statistical_scopes = self.inline_statistical_scopes.borrow();
        stats.inline_statistical_scope_files = statistical_scopes.len();
        stats.inline_statistical_scope_bytes = statistical_scope_map_bytes(&statistical_scopes);

        stats
    }

    pub fn fast_diagnostics(&self, path: impl AsRef<Path>) -> Vec<Diagnostic> {
        let path = normalize_path(path.as_ref());
        if self.config_for_path(&path).language == crate::ProjectLanguage::Luau {
            return vec![crate::Diagnostic::error(
                &path,
                1,
                1,
                "Luau projects require the upstream diagnostic query; legacy analysis is disabled",
            )
            .with_code(crate::DiagnosticCode::CONFIG_PARSE)];
        }
        let Some(source) = self.vfs.source(&path) else {
            return Vec::new();
        };
        let Some(kind) = self.vfs.kind(&path) else {
            return Vec::new();
        };

        fast_diagnostics_for_source(
            &path,
            source,
            analysis_source_kind(kind),
            self.config_for_path(&path),
        )
    }

    pub fn document_links(&self, path: impl AsRef<Path>) -> Vec<ModuleLink> {
        self.current_analysis_file(path.as_ref())
            .map(|file| file.require_edges.clone())
            .unwrap_or_default()
    }

    /// Resolve authored stock Lua require links without checking the project.
    pub fn stock_lua_document_links(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        config: &super::luau_project_config::EffectiveLuauConfig,
        cancellation: &super::luau_spike::LuauCancellation,
    ) -> Result<Vec<ModuleLink>, super::luau_spike::LuauError> {
        use super::luau_spike::LuauError;
        if cancellation.is_cancelled() {
            return Err(LuauError::Cancelled);
        }
        let Some((_, Some(parsed))) = self.stock_lua_document(path) else {
            return Ok(Vec::new());
        };
        let snapshot = self.luau_vfs_snapshot()?;
        let modules = self.module_path_index(&snapshot);
        self.luau_projects
            .lock()
            .map_err(|_| LuauError::Transport("Luau project session lock poisoned".to_owned()))?
            .entry(workspace.root().to_path_buf())
            .or_default()
            .stock_document_links(
                self.revision,
                &snapshot,
                workspace,
                &modules,
                config,
                &parsed,
                Some(cancellation),
            )
    }

    /// Cursor queries on source-backed LuaCATS type names and generic binders.
    pub fn stock_lua_annotation_query(
        &self,
        path: &Path,
        position: SourcePosition,
        operation: super::luau_spike::LuauEditorOperation,
        options: Option<&super::luau_spike::LuauEditorOptions>,
    ) -> Option<super::luau_spike::LuauQueryDetails> {
        if !super::stock_lua_navigation::is_annotation_line(self.vfs.source(path)?, position.line) {
            return None;
        }
        let (_, parsed) = self.stock_lua_document(path)?;
        super::stock_lua_navigation::annotation_query(
            parsed?.as_ref(),
            position,
            operation,
            options,
        )
    }

    pub fn stock_lua_semantic_tokens(&self, path: &Path) -> Option<Vec<SemanticToken>> {
        let (_, parsed) = self.stock_lua_document(path)?;
        Some(super::stock_lua_navigation::semantic_tokens(
            parsed?.as_ref(),
        ))
    }

    /// Literal local hints for an authored Lua body outside Luau's grammar.
    pub fn stock_lua_literal_inlay_hints(
        &self,
        path: &Path,
        range: SourceSpan,
    ) -> Option<Vec<super::luau_spike::LuauInlayHint>> {
        let (_, parsed) = self.stock_lua_document(path)?;
        Some(parsed.map_or_else(Vec::new, |parsed| {
            super::stock_lua_navigation::literal_inlay_hints(&parsed, range)
        }))
    }

    /// Authored lexical names in stock LuaJIT syntax outside Luau's grammar.
    pub fn stock_luajit_lexical_query(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        position: SourcePosition,
        operation: super::luau_spike::LuauEditorOperation,
        options: Option<&super::luau_spike::LuauEditorOptions>,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<Option<super::luau_spike::LuauQueryDetails>, super::luau_spike::LuauError> {
        use super::luau_spike::LuauError;
        if !self.needs_stock_luajit_lexical_facts(workspace, path, cancellation)? {
            return Ok(None);
        }
        let Some((_, Some(parsed))) = self.stock_lua_document(path) else {
            return Ok(None);
        };
        let details =
            super::stock_lua_navigation::lexical_query(&parsed, position, operation, options);
        if cancellation.is_some_and(super::luau_spike::LuauCancellation::is_cancelled) {
            return Err(LuauError::Cancelled);
        }
        Ok(details)
    }

    /// Exact scalar initializers of unreassigned locals in stock LuaJIT
    /// documents that need the stock syntax parser.
    pub fn stock_luajit_literal_binding(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        position: SourcePosition,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<Option<super::StockLuaLiteralBinding>, super::luau_spike::LuauError> {
        use super::luau_spike::LuauError;
        if workspace.target().lua_version != crate::project_model::LuaVersion::LuaJit
            || !self.needs_stock_luajit_lexical_facts(workspace, path, cancellation)?
        {
            return Ok(None);
        }
        let binding = self
            .stock_lua_document(path)
            .and_then(|(_, parsed)| parsed)
            .and_then(|parsed| super::stock_lua_navigation::literal_binding(&parsed, position));
        if cancellation.is_some_and(super::luau_spike::LuauCancellation::is_cancelled) {
            return Err(LuauError::Cancelled);
        }
        Ok(binding)
    }

    pub(super) fn needs_stock_luajit_lexical_facts(
        &self,
        workspace: &crate::ProjectWorkspace,
        path: &Path,
        cancellation: Option<&super::luau_spike::LuauCancellation>,
    ) -> Result<bool, super::luau_spike::LuauError> {
        use super::luau_spike::LuauError;
        if self.vfs.kind(path) != Some(crate::VfsSourceKind::Lua)
            || workspace.is_ignored(path)
            || workspace.luau_adoption_diagnostic(path).is_some()
        {
            return Ok(false);
        }
        let snapshot = self.luau_vfs_snapshot()?;
        let mut projects = self
            .luau_projects
            .lock()
            .map_err(|_| LuauError::Transport("Luau project session lock poisoned".to_owned()))?;
        projects
            .entry(workspace.root().to_path_buf())
            .or_default()
            .needs_stock_lua_lexical_facts(self.revision, &snapshot, path, cancellation)
    }

    pub fn document_highlights(
        &self,
        path: impl AsRef<Path>,
        position: SourcePosition,
    ) -> Vec<DocumentHighlight> {
        self.current_analysis_file(path.as_ref())
            .and_then(|file| {
                document_highlights_parsed_source(file.parsed.as_ref().ok()?, position).ok()
            })
            .unwrap_or_default()
    }

    pub fn document_symbols(&self, path: impl AsRef<Path>) -> Vec<DocumentSymbol> {
        let path = path.as_ref();
        if let Some((_, parsed)) = self.stock_lua_document(path) {
            return parsed
                .as_deref()
                .map(crate::document_symbol::document_symbols_parsed_source)
                .unwrap_or_default();
        }
        self.current_analysis_file(path)
            .and_then(|file| {
                Some(document_symbols_parsed_source_with_hir(
                    file.parsed.as_ref().ok()?,
                    file.hir()?,
                ))
            })
            .unwrap_or_default()
    }

    pub fn selection_ranges(
        &self,
        path: impl AsRef<Path>,
        positions: &[SourcePosition],
    ) -> Vec<Option<SelectionRange>> {
        let path = path.as_ref();
        if let Some((source, parsed)) = self.stock_lua_document(path) {
            return selection_ranges_source(
                source,
                parsed.and_then(|parsed| parsed.span),
                positions,
            );
        }
        let Some(file) = self.current_analysis_file(path) else {
            return Vec::new();
        };
        let file_span = file.parsed.as_ref().ok().and_then(|parsed| parsed.span);

        selection_ranges_source(&file.source, file_span, positions)
    }

    pub fn folding_ranges(&self, path: impl AsRef<Path>) -> Vec<FoldingRange> {
        let path = path.as_ref();
        if let Some((source, parsed)) = self.stock_lua_document(path) {
            return parsed.as_deref().map_or_else(
                || folding_ranges_source(source, &[]),
                crate::folding_range::folding_ranges_parsed_source,
            );
        }
        let Some(file) = self.current_analysis_file(path) else {
            return Vec::new();
        };
        let type_alias_spans = file
            .parsed
            .as_ref()
            .ok()
            .map(|parsed| {
                parsed
                    .type_aliases
                    .iter()
                    .filter_map(|alias| alias.span)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        folding_ranges_source(&file.source, &type_alias_spans)
    }

    /// Authored stock Lua structure is independent of the project type environment.
    fn stock_lua_document(&self, path: &Path) -> Option<(&str, Option<Arc<ParsedSource>>)> {
        self.stock_lua_parse(path)
            .map(|(source, parsed)| (source, parsed.ok()))
    }

    fn stock_lua_parse(&self, path: &Path) -> Option<StockLuaParse<'_>> {
        if self.vfs.kind(path) != Some(crate::VfsSourceKind::Lua) {
            return None;
        }
        let source = self.vfs.source(path)?;
        let mut cache = self.cache.borrow_mut();
        let (parsed, hit) = cache.cached_parsed_file(path, source, AnalysisSourceKind::Lua);
        cache.record_parse_cache_lookup(hit);
        Some((source, parsed))
    }

    pub fn documentation_annotation_hover(
        &self,
        path: &Path,
        position: SourcePosition,
    ) -> Option<Hover> {
        let kind = self.vfs.kind(path)?;
        if kind == crate::VfsSourceKind::Dialogue {
            return None;
        }
        let source = self.vfs.source(path)?;
        crate::annotation_tags::hover(source, position, kind == crate::VfsSourceKind::Lua)
    }

    pub fn documentation_annotation_completions(
        &self,
        path: &Path,
        position: SourcePosition,
        include_stock_types: bool,
    ) -> Option<Vec<Completion>> {
        use crate::completion::context::{documentation_annotation_context, CompletionContext};
        let kind = self.vfs.kind(path)?;
        if kind == crate::VfsSourceKind::Dialogue {
            return None;
        }
        let stock_lua = kind == crate::VfsSourceKind::Lua;
        let source = self.vfs.source(path)?;
        let context =
            documentation_annotation_context(source, position, stock_lua && include_stock_types)?;
        if !crate::parser::is_documentation_comment(source, position.line, stock_lua) {
            return Some(Vec::new());
        }
        match context {
            CompletionContext::AnnotationTag { prefix } => {
                Some(crate::completion::complete_annotation_tags(&prefix))
            }
            CompletionContext::TypeAnnotation { prefix, .. } => {
                let parsed = self.stock_lua_document(path)?.1;
                let annotations = parsed
                    .as_ref()
                    .map_or(&[][..], |parsed| parsed.lua_doc_annotations.as_slice());
                Some(crate::completion::complete_authored_lua_doc_types(
                    annotations,
                    &prefix,
                ))
            }
            _ => None,
        }
    }

    pub fn invalidate_luau_project_inputs(&mut self) {
        self.bump_revision();
    }

    /// Exact overlay-first VFS text for protocol coordinate conversion.
    pub fn source_text(&self, path: &Path) -> Option<&str> {
        self.vfs.source(path)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn bump_module_path_revision(&mut self) {
        self.module_path_revision = self.module_path_revision.saturating_add(1);
    }

    fn has_module_path(&self, path: &Path) -> bool {
        self.indexed_module_paths.contains(path) || self.vfs.file_id(path).is_some()
    }

    pub(super) fn module_path_index(&self, vfs: &VfsSnapshot) -> Arc<ModulePathIndex> {
        let mut cache = self
            .module_path_index_cache
            .lock()
            .expect("module path index cache lock poisoned");

        if let Some(cached) = cache
            .as_ref()
            .filter(|cached| cached.revision == self.module_path_revision)
        {
            return Arc::clone(&cached.index);
        }

        let index = Arc::new(ModulePathIndex::build(
            &self.module_path_workspaces,
            self.indexed_module_paths
                .iter()
                .map(PathBuf::as_path)
                .chain(vfs.files().map(|file| file.path())),
            vfs.source_roots(),
            self.require_path_separator,
        ));

        cache.replace(CachedModulePathIndex {
            revision: self.module_path_revision,
            index: Arc::clone(&index),
        });

        index
    }

    /// The legacy cache entry for the exact source and kind, used by the
    /// regression covering opportunistic inline validation.
    #[cfg(test)]
    fn peek_current_analysis_file(&self, path: &Path) -> Option<AnalysisFile> {
        let path = normalize_path(path);
        let source = self.vfs.source(&path)?;
        let kind = analysis_source_kind(self.vfs.kind(&path)?);
        let cache = self.cache.borrow();
        let cached = cache.files.get(&path)?;

        (cached.file.source == source && cached.kind == kind).then(|| cached.file.clone())
    }

    fn peek_current_parse_errors(&self, path: &Path) -> Option<Vec<Diagnostic>> {
        let path = normalize_path(path);
        let source = self.vfs.source(&path)?;
        let kind = self.vfs.kind(&path).map(analysis_source_kind)?;
        let cache = self.cache.borrow();
        let cached = cache.files.get(&path)?;
        if cached.file.source != source || cached.kind != kind {
            return None;
        }
        Some(
            cached
                .file
                .parsed
                .as_ref()
                .err()
                .cloned()
                .unwrap_or_default(),
        )
    }

    fn peek_current_statistical_scope(
        &self,
        path: &Path,
    ) -> Option<crate::inline_completion::statistical::StatisticalScopeFacts> {
        if !self.inline_statistical_enabled {
            return None;
        }
        let path = normalize_path(path);
        let source = self.vfs.source(&path)?;
        if analysis_source_kind(self.vfs.kind(&path)?) != AnalysisSourceKind::Tua
            || !crate::inline_completion::within_inline_validation_parse_cap(
                AnalysisSourceKind::Tua,
                source.len(),
            )
        {
            return None;
        }
        // Scope extraction happens only while publishing successful analysis,
        // never on the request path. Facts before the first changed character
        // retain their exact spans. Beyond that boundary the predictor treats
        // bare identifiers as conservative bound slots, so forward typing does
        // not trigger analysis or reuse stale declaration classifications.
        let facts = self.inline_statistical_scopes.borrow();
        Some(if let Some(entry) = facts.get(&path) {
            let common_prefix_bytes = if source == entry.source.as_ref() {
                source.len()
            } else {
                source
                    .chars()
                    .zip(entry.source.chars())
                    .take_while(|(current, previous)| current == previous)
                    .map(|(character, _)| character.len_utf8())
                    .sum()
            };
            entry
                .facts
                .clone()
                .restricted_to_common_prefix(common_prefix_bytes)
        } else {
            // Missing analysis facts are not permission to treat identifiers
            // as globals. The predictor classifies every bare identifier in
            // this cold source as a bound slot and therefore cannot emit a
            // project-local name that is absent from the current context.
            crate::inline_completion::statistical::StatisticalScopeFacts::default()
                .restricted_to_common_prefix(0)
        })
    }

    /// Whether the current source parsed, from the cache only. `None` when the
    /// cache has no entry for the current source.
    #[cfg(test)]
    pub(crate) fn peek_current_source_parses(&self, path: impl AsRef<Path>) -> Option<bool> {
        self.peek_current_analysis_file(path.as_ref())
            .map(|file| file.parsed.is_ok())
    }

    /// Capture the immutable, source-local inputs for inline completion. This
    /// never builds analysis or takes a snapshot; cached parse errors are used
    /// only when an exact current-source entry already exists.
    pub fn prepare_local_inline_completion(
        &self,
        path: impl AsRef<Path>,
    ) -> Option<crate::PreparedInlineCompletion> {
        self.prepare_local_inline_completion_with_project(path, false)
    }

    pub fn prepare_local_inline_completion_with_project(
        &self,
        path: impl AsRef<Path>,
        include_project: bool,
    ) -> Option<crate::PreparedInlineCompletion> {
        self.prepare_local_inline_completion_with_sources(path, include_project, false)
    }

    fn native_inline_pattern_targets(&self, _path: &Path) -> Option<BTreeSet<PathBuf>> {
        {
            let path = _path;
            let version = self.vfs.source_version(path)?;
            let projects = self.luau_projects.try_lock().ok()?;
            let (_, project) = projects
                .iter()
                .filter(|(root, _)| path.starts_with(root))
                .max_by_key(|(root, _)| root.components().count())?;
            project.inline_pattern_targets(
                self.revision,
                path,
                version,
                self.project_pattern_limits.max_related_targets,
            )
        }
    }

    pub fn prepare_local_inline_completion_with_sources(
        &self,
        path: impl AsRef<Path>,
        include_project: bool,
        include_statistical: bool,
    ) -> Option<crate::PreparedInlineCompletion> {
        let path = normalize_path(path.as_ref());
        let adopted = self.config_for_path(&path).language == crate::ProjectLanguage::Luau;
        let source = self.vfs.source(&path)?.to_owned();
        let kind = self.vfs.kind(&path).map(analysis_source_kind)?;
        let baseline_parse_errors = (!adopted)
            .then(|| self.peek_current_parse_errors(&path))
            .flatten();
        self.inline_completion_stats
            .requests
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let counter = if baseline_parse_errors.is_some() {
            &self.inline_completion_stats.cache_peek_hits
        } else {
            &self.inline_completion_stats.cache_peek_misses
        };
        counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        // Adopted retrieval consumes the current native dependency set.
        // A speculative request never acquires the checker or scans source.
        let native_targets = (adopted && (include_project || include_statistical))
            .then(|| self.native_inline_pattern_targets(&path))
            .flatten();
        let statistical_scope = if !include_statistical {
            None
        } else if adopted {
            if self.inline_statistical_enabled
                && kind == AnalysisSourceKind::Tua
                && source.len() <= crate::inline_completion::statistical::MAX_SOURCE_BYTES
            {
                self.vfs.source_version(&path).and_then(|version| {
                    self.project_pattern_corpus
                        .native_statistical_scope(&path, &source, version)
                })
            } else {
                None
            }
        } else {
            self.peek_current_statistical_scope(&path)
        };
        let project = ((!adopted && (include_project || include_statistical))
            || native_targets.is_some()
            || statistical_scope.is_some())
        .then(|| {
            // Capture the live epoch before any immutable project value. A
            // concurrent generation change or clear after this point makes
            // the prepared request stale instead of blessing the old corpus
            // with the new epoch.
            let eligibility_epoch = self.project_pattern_eligibility.epoch();
            crate::inline_completion::PreparedProjectCompletion {
                corpus: Arc::clone(&self.project_pattern_corpus),
                versions: self.vfs.source_versions(),
                eligibility: Arc::clone(&self.project_pattern_eligibility),
                generation: self.project_pattern_eligibility.generation(),
                eligibility_epoch,
                limits: self.project_pattern_limits,
                native_targets,
            }
        });
        let include_ecs = self.config_for_path(&path).ecs.enabled;
        Some(crate::PreparedInlineCompletion {
            path,
            source,
            kind,
            adopted,
            include_ecs,
            baseline_parse_errors,
            project,
            statistical_scope,
            stats: std::sync::Arc::clone(&self.inline_completion_stats),
        })
    }

    /// Convenience form of [`Self::prepare_local_inline_completion`] for
    /// callers that already execute directly on the host.
    pub fn local_inline_completion(
        &self,
        path: impl AsRef<Path>,
        position: SourcePosition,
        options: &crate::InlineCompletionOptions,
        budget: &crate::InlineCompletionBudget,
        cancelled: &std::sync::atomic::AtomicBool,
    ) -> Vec<crate::InlineCompletionCandidate> {
        let Some(prepared) = self.prepare_local_inline_completion_with_sources(
            path,
            options.project,
            options.statistical,
        ) else {
            return Vec::new();
        };
        prepared.complete(position, options, budget, cancelled)
    }

    /// Capture one file's immutable corpus-build input from the effective VFS
    /// source. This copies source text but never parses or loads a project
    /// model, so the returned value can be moved to a background worker.
    pub fn prepare_project_pattern_file(
        &self,
        path: impl AsRef<Path>,
    ) -> Option<crate::PatternCorpusBuildInput> {
        let path = normalize_path(path.as_ref());
        let kind = analysis_source_kind(self.vfs.kind(&path)?);
        let include_exact = self.project_pattern_exact_enabled.unwrap_or(true);
        let adopted = self.config_for_path(&path).language == crate::ProjectLanguage::Luau;
        let include_statistical = self.inline_statistical_enabled;
        if !include_exact && (!include_statistical || kind != AnalysisSourceKind::Tua) {
            return None;
        }
        Some(crate::PatternCorpusBuildInput::new(
            path.clone(),
            self.vfs.source(&path)?.to_owned(),
            kind,
            self.vfs.source_version(&path)?,
            include_exact,
            include_statistical,
            adopted,
        ))
    }

    /// Source size without cloning the source. Background scheduling uses
    /// this to reject oversized files before preparing owned build input.
    pub fn project_pattern_source_bytes(&self, path: impl AsRef<Path>) -> Option<usize> {
        self.vfs.source(path).map(str::len)
    }

    /// Immediately invalidate project-pattern queries for older eligibility
    /// inputs. Rebuilding remains asynchronous; no table work occurs here.
    pub fn set_project_pattern_eligibility_generation(&mut self, generation: u64) {
        self.project_pattern_eligibility.set_generation(generation);
    }

    pub fn set_project_pattern_limits(&mut self, limits: crate::PatternCorpusLimits) {
        self.project_pattern_limits = limits;
    }

    pub fn project_pattern_corpus_stats(&self) -> crate::PatternCorpusStats {
        self.project_pattern_corpus.stats()
    }

    pub fn project_pattern_corpus(&self) -> Arc<crate::ProjectPatternCorpus> {
        Arc::clone(&self.project_pattern_corpus)
    }

    /// Replace the published corpus with an empty value immediately, while
    /// returning ownership of the retired storage for off-coordinator drop.
    pub fn clear_project_pattern_corpus(&mut self) -> Option<crate::RetiredProjectPatternCorpus> {
        self.project_pattern_eligibility.invalidate();
        if self.project_pattern_corpus.stats().files == 0
            && self.project_pattern_corpus.stats().overlay_files == 0
        {
            return None;
        }
        let empty = Arc::new(crate::ProjectPatternCorpus::empty(
            self.project_pattern_eligibility.generation(),
            Some(self.vfs.lineage()),
        ));
        let retired = std::mem::replace(&mut self.project_pattern_corpus, empty);
        Some(crate::RetiredProjectPatternCorpus(retired))
    }

    pub fn prepare_project_pattern_tombstone(
        &self,
        path: impl AsRef<Path>,
    ) -> crate::PatternCorpusTombstone {
        let path = normalize_path(path.as_ref());
        crate::PatternCorpusTombstone {
            expected_version: self.vfs.source_version(&path),
            path,
            lineage: self.vfs.lineage(),
        }
    }

    /// Adopt independently validated files into a new immutable corpus value.
    /// A generation mismatch rejects the whole batch; a stale file rejects
    /// only that file so useful work from the same batch is retained.
    pub fn adopt_project_pattern_batch(
        &mut self,
        generation: u64,
        entries: impl IntoIterator<Item = crate::PatternCorpusBatchEntry>,
    ) -> crate::CorpusAdoptionResult {
        let _profile = profile::span("inline.index.adopt_core");
        let mut result = crate::CorpusAdoptionResult::default();
        if generation != self.project_pattern_eligibility.generation() {
            result.generation_rejected = true;
            result.entries = entries
                .into_iter()
                .map(|entry| crate::CorpusEntryAdoption {
                    path: normalize_path(match &entry {
                        crate::PatternCorpusBatchEntry::File(outcome) => outcome.path(),
                        crate::PatternCorpusBatchEntry::Tombstone(tombstone) => tombstone.path(),
                    }),
                    status: crate::CorpusEntryAdoptionStatus::GenerationMismatch,
                })
                .collect();
            result
                .entries
                .sort_by(|left, right| left.path.cmp(&right.path));
            return result;
        }
        let lineage = self.vfs.lineage();
        let corpus = if self.project_pattern_corpus.eligibility_generation() == generation
            && self.project_pattern_corpus.lineage() == Some(lineage)
        {
            (*self.project_pattern_corpus).clone()
        } else {
            crate::ProjectPatternCorpus::empty(generation, Some(lineage))
        };
        let mut mutations = Vec::new();
        for entry in entries {
            match entry {
                crate::PatternCorpusBatchEntry::Tombstone(tombstone) => {
                    if tombstone.lineage != lineage {
                        result.lineage_rejected = true;
                        result.stale += 1;
                        result.entries.push(crate::CorpusEntryAdoption {
                            path: tombstone.path,
                            status: crate::CorpusEntryAdoptionStatus::WrongLineage,
                        });
                    } else if self.vfs.source_version(&tombstone.path) != tombstone.expected_version
                    {
                        result.stale += 1;
                        result.entries.push(crate::CorpusEntryAdoption {
                            path: tombstone.path,
                            status: crate::CorpusEntryAdoptionStatus::Stale,
                        });
                    } else {
                        mutations.push(
                            crate::inline_completion::ValidatedCorpusMutation::Tombstone {
                                path: tombstone.path,
                                skipped: false,
                            },
                        );
                    }
                }
                crate::PatternCorpusBatchEntry::File(outcome) => {
                    let path = normalize_path(outcome.path());
                    if outcome.version().lineage() != lineage {
                        result.lineage_rejected = true;
                        result.stale += 1;
                        result.entries.push(crate::CorpusEntryAdoption {
                            path,
                            status: crate::CorpusEntryAdoptionStatus::WrongLineage,
                        });
                        continue;
                    }
                    if self.vfs.source_version(&path) != Some(outcome.version()) {
                        result.stale += 1;
                        result.entries.push(crate::CorpusEntryAdoption {
                            path,
                            status: crate::CorpusEntryAdoptionStatus::Stale,
                        });
                        continue;
                    }
                    match outcome {
                        crate::PatternCorpusBuildOutcome::Built(build) => {
                            mutations.push(
                                crate::inline_completion::ValidatedCorpusMutation::File(build),
                            );
                        }
                        crate::PatternCorpusBuildOutcome::Skipped { .. } => {
                            mutations.push(
                                crate::inline_completion::ValidatedCorpusMutation::Tombstone {
                                    path,
                                    skipped: true,
                                },
                            );
                        }
                    }
                }
            }
        }
        if mutations.is_empty() {
            result
                .entries
                .sort_by(|left, right| left.path.cmp(&right.path));
            result.needs_remerge = corpus.needs_remerge(self.project_pattern_limits);
            return result;
        }
        let (corpus, admissions) = corpus.with_batch(mutations, self.project_pattern_limits);
        for admission in &admissions {
            match admission.status {
                crate::CorpusEntryAdoptionStatus::Adopted => result.adopted += 1,
                crate::CorpusEntryAdoptionStatus::Tombstoned => result.tombstoned += 1,
                crate::CorpusEntryAdoptionStatus::Skipped => result.skipped += 1,
                crate::CorpusEntryAdoptionStatus::OverBudget => result.over_budget += 1,
                crate::CorpusEntryAdoptionStatus::FileLimit => result.file_limit += 1,
                crate::CorpusEntryAdoptionStatus::Stale
                | crate::CorpusEntryAdoptionStatus::GenerationMismatch
                | crate::CorpusEntryAdoptionStatus::WrongLineage => {}
            }
        }
        result.entries.extend(admissions);
        result
            .entries
            .sort_by(|left, right| left.path.cmp(&right.path));
        result.needs_remerge = corpus.needs_remerge(self.project_pattern_limits);
        self.project_pattern_corpus = Arc::new(corpus);
        result
    }

    pub fn tombstone_project_pattern_file(
        &mut self,
        generation: u64,
        path: impl AsRef<Path>,
    ) -> bool {
        if generation != self.project_pattern_eligibility.generation() {
            return false;
        }
        let tombstone = self.prepare_project_pattern_tombstone(path);
        let result = self.adopt_project_pattern_batch(
            generation,
            [crate::PatternCorpusBatchEntry::Tombstone(tombstone)],
        );
        !result.generation_rejected && !result.lineage_rejected && result.stale == 0
    }

    pub fn prepare_project_pattern_remerge(&self) -> Option<crate::PreparedPatternCorpusRemerge> {
        let _profile = profile::span("inline.index.prepare_remerge");
        if self.project_pattern_corpus.eligibility_generation()
            != self.project_pattern_eligibility.generation()
        {
            return None;
        }
        crate::ProjectPatternCorpus::prepare_remerge(
            Arc::clone(&self.project_pattern_corpus),
            self.vfs.lineage(),
        )
    }

    pub fn adopt_project_pattern_remerge(
        &mut self,
        outcome: crate::PatternCorpusRemergeOutcome,
    ) -> bool {
        self.try_adopt_project_pattern_remerge(outcome).is_ok()
    }

    /// Adopt a worker-built remerge without releasing either accepted old
    /// storage or a rejected worker result on the coordinator thread.
    pub fn try_adopt_project_pattern_remerge(
        &mut self,
        outcome: crate::PatternCorpusRemergeOutcome,
    ) -> Result<crate::RetiredProjectPatternCorpus, crate::PatternCorpusRemergeOutcome> {
        let _profile = profile::span("inline.index.adopt_remerge_core");
        if outcome.generation() != self.project_pattern_eligibility.generation()
            || outcome.lineage() != self.vfs.lineage()
            || !Arc::ptr_eq(outcome.source(), &self.project_pattern_corpus)
            || outcome
                .versions()
                .iter()
                .any(|(path, version)| self.vfs.source_version(path) != Some(*version))
            || outcome.merged_bytes() > self.project_pattern_limits.max_bytes
        {
            return Err(outcome);
        }
        let retired = crate::RetiredProjectPatternCorpus(Arc::clone(outcome.source()));
        let merged = outcome.into_merged();
        self.project_pattern_corpus = Arc::new(merged);
        Ok(retired)
    }

    /// Query only immutable corpus state plus effective VFS versions/source.
    /// No analysis, project model, filesystem, or snapshot work is performed.
    pub fn project_pattern_matches(
        &self,
        path: impl AsRef<Path>,
        prefix: &str,
        active_line: usize,
        max_results: usize,
        budget: &crate::InlineCompletionBudget,
        cancelled: &std::sync::atomic::AtomicBool,
    ) -> Vec<crate::PatternCorpusMatch> {
        let path = normalize_path(path.as_ref());
        let Some(source) = self.vfs.source(&path) else {
            return Vec::new();
        };
        let request = crate::inline_completion::PatternCorpusQuery {
            generation: self.project_pattern_eligibility.generation(),
            active_path: &path,
            active_source: source,
            prefix,
            active_line,
            max_results,
            max_active_source_bytes: self.project_pattern_limits.max_active_source_bytes,
            max_query_patterns: self.project_pattern_limits.max_query_patterns,
            max_query_prefix_bytes: self.project_pattern_limits.max_query_prefix_bytes,
            max_related_targets: self.project_pattern_limits.max_related_targets,
            rank_same_directory: self.project_pattern_limits.rank_same_directory,
            rest_of_project_only: false,
            budget: *budget,
            cancelled,
        };
        let current = |candidate: &Path| self.vfs.source_version(candidate);
        if self.config_for_path(&path).language == crate::ProjectLanguage::Luau {
            let Some(targets) = self.native_inline_pattern_targets(&path) else {
                return Vec::new();
            };
            self.project_pattern_corpus
                .query_with_targets(request, Some(&targets), current)
        } else {
            self.project_pattern_corpus.query(request, current)
        }
    }

    pub fn project_declared_love_callbacks(&self) -> BTreeSet<String> {
        let cancelled = std::sync::atomic::AtomicBool::new(false);
        self.project_pattern_corpus
            .declared_love_callbacks(
                self.project_pattern_eligibility.generation(),
                self.vfs.lineage(),
                self.project_pattern_limits.max_callback_support_checks,
                crate::InlineCompletionBudget::unlimited(),
                &cancelled,
                |path| self.vfs.source_version(path),
            )
            .unwrap_or_default()
    }

    fn current_analysis_file(&self, path: &Path) -> Option<AnalysisFile> {
        let path = normalize_path(path);
        if self.config_for_path(&path).language == crate::ProjectLanguage::Luau {
            return None;
        }
        let _profile = profile::span_for_path("analysis.current_file", &path);
        let source = self.vfs.source(&path)?;
        let kind = analysis_source_kind(self.vfs.kind(&path)?);
        let source_roots = self.vfs.options().source_roots.clone();
        Some(self.cache.borrow_mut().cached_file(
            &path,
            source,
            kind,
            AnalysisBuildContext {
                config: self.config_for_path(&path),
                source_roots: &source_roots,
            },
        ))
    }

    fn invalidate_all_analysis(&mut self) {
        self.cache.borrow_mut().invalidate_all();
        Arc::make_mut(self.inline_statistical_scopes.get_mut()).clear();
    }

    fn publish_inline_statistical_scope(&self, path: &Path, file: &AnalysisFile) {
        if !self.inline_statistical_enabled
            || file.kind != AnalysisSourceKind::Tua
            || !crate::inline_completion::within_inline_validation_parse_cap(
                AnalysisSourceKind::Tua,
                file.source.len(),
            )
        {
            return;
        }
        let Ok(parsed) = &file.parsed else {
            return;
        };
        let Some(scope) = file.scope() else {
            return;
        };
        insert_statistical_scope(
            Arc::make_mut(&mut self.inline_statistical_scopes.borrow_mut()),
            path.to_path_buf(),
            InlineStatisticalScopeEntry {
                facts:
                    crate::inline_completion::statistical::StatisticalScopeFacts::from_parsed_scope(
                        parsed, scope,
                    ),
                source: Arc::from(parsed.source.as_str()),
                // Scheduling priority is not an ownership signal: related
                // dependencies are also warmed at High priority. Only an
                // editor overlay is protected from bounded-cache eviction.
                pinned_open_document: self.vfs.is_open(path),
            },
        );
    }
}

fn statistical_scope_map_bytes(scopes: &BTreeMap<PathBuf, InlineStatisticalScopeEntry>) -> usize {
    std::mem::size_of_val(scopes)
        + scopes
            .iter()
            .map(|(path, entry)| {
                64 + path.as_os_str().len() + entry.source.len() + entry.facts.approximate_bytes()
            })
            .sum::<usize>()
}

fn insert_statistical_scope(
    scopes: &mut BTreeMap<PathBuf, InlineStatisticalScopeEntry>,
    path: PathBuf,
    entry: InlineStatisticalScopeEntry,
) {
    let protected = path.clone();
    scopes.insert(path, entry);
    while scopes.len() > crate::inline_completion::statistical::MAX_SCOPE_FACT_FILES
        || statistical_scope_map_bytes(scopes)
            > crate::inline_completion::statistical::MAX_SCOPE_FACT_BYTES
    {
        let Some(last) = scopes
            .iter()
            .rev()
            .find(|(candidate, entry)| **candidate != protected && !entry.pinned_open_document)
            .map(|(candidate, _)| candidate.clone())
            .or_else(|| {
                scopes
                    .keys()
                    .rev()
                    .find(|candidate| **candidate != protected)
                    .cloned()
            })
            .or_else(|| scopes.keys().next_back().cloned())
        else {
            break;
        };
        scopes.remove(&last);
    }
}
