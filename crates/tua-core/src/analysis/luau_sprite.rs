//! Shared native Sprite inspector and geometry diagnostics. The retained Luau
//! source facts are the sole language input, and the captured AssetIndex the
//! sole asset input. CLI, LSP and API use the same model.
use super::luau_project::LuauProjectAnalysis;
use super::AnalysisHost;
use crate::sprite::luau;
use crate::{Diagnostic, InspectorItem, ProjectWorkspace, SourcePosition};

impl AnalysisHost {
    fn current_sprite_source<'a>(&'a self, analysis: &LuauProjectAnalysis) -> Option<&'a str> {
        analysis
            .analysis
            .stamp
            .matches(self.revision, &self.vfs.snapshot())
            .then(|| self.source_text(&analysis.analysis.entry))
            .flatten()
    }

    pub(crate) fn adopted_sprite_diagnostics(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
    ) -> Vec<Diagnostic> {
        let Some(source) = self.current_sprite_source(analysis) else {
            return Vec::new();
        };
        let path = &analysis.analysis.entry;
        luau::project(path, source, &analysis.analysis.sprite_previews)
            .iter()
            .flat_map(|sprite| {
                let assets =
                    sprite.image_metadata(&workspace.asset_roots(), self.asset_index.as_ref());
                sprite.diagnostics(path, &assets)
            })
            .collect()
    }

    pub fn adopted_sprite_inspections(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
        position: Option<SourcePosition>,
    ) -> Vec<InspectorItem> {
        let Some(source) = self.current_sprite_source(analysis) else {
            return Vec::new();
        };
        let path = &analysis.analysis.entry;
        let roots = workspace.asset_roots();
        luau::project(path, source, &analysis.analysis.sprite_previews)
            .iter()
            .filter(|sprite| position.is_none_or(|position| sprite.contains(position)))
            .filter_map(|sprite| sprite.inspection(path, &roots, self.asset_index.as_ref()))
            .collect()
    }
}
