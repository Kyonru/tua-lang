//! Shared source classification for the project and analysis model.
//!
//! The project marker controls typed source admission. Unmarked projects
//! use their configured extension to identify files that need conversion.

use std::path::Path;

use super::{path_matches_any_root, ProjectFileAssociation};
use crate::vfs::VfsSourceKind;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectLanguage {
    #[default]
    #[serde(skip_deserializing)]
    Unmarked,
    Luau,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectSourceKind {
    Typed,
    Declaration,
    Lua,
    Dialogue,
    Configuration,
    Other,
}

impl ProjectSourceKind {
    pub fn vfs_kind(self) -> Option<VfsSourceKind> {
        match self {
            Self::Typed | Self::Declaration => Some(VfsSourceKind::Tua),
            Self::Lua => Some(VfsSourceKind::Lua),
            Self::Dialogue => Some(VfsSourceKind::Dialogue),
            Self::Configuration | Self::Other => None,
        }
    }

    pub fn is_typed(self) -> bool {
        matches!(self, Self::Typed | Self::Declaration)
    }

    pub fn has_runtime_module(self) -> bool {
        matches!(self, Self::Typed | Self::Lua | Self::Dialogue)
    }
}

/// Classify an authored path without filesystem discovery or syntax guessing.
/// A definition is an analysis input with an independent runtime identity.
/// File-association and type-library policy is applied by ProjectWorkspace.
pub fn classify_source_path(
    path: &Path,
    language: ProjectLanguage,
    configured_extension: &str,
) -> ProjectSourceKind {
    let extension = path.extension().and_then(|value| value.to_str());
    if path.file_name().is_some_and(|name| name == ".luaurc") {
        return ProjectSourceKind::Configuration;
    }
    if extension == Some("tdialogue") {
        return ProjectSourceKind::Dialogue;
    }
    // Plain Lua is passthrough in Luau projects, even if an old config once
    // used it as a typed extension. The migration marker validator rejects
    // that configuration rather than silently reinterpreting it.
    if language == ProjectLanguage::Luau && extension == Some("lua") {
        return ProjectSourceKind::Lua;
    }
    let typed = extension.is_some_and(|extension| {
        extension == configured_extension
            || language == ProjectLanguage::Luau && matches!(extension, "tua" | "luau")
    });
    if typed {
        typed_source_kind(path)
    } else if extension == Some("lua") {
        ProjectSourceKind::Lua
    } else {
        ProjectSourceKind::Other
    }
}

fn typed_source_kind(path: &Path) -> ProjectSourceKind {
    if path
        .file_stem()
        .and_then(|value| value.to_str())
        .is_some_and(|stem| stem.ends_with(".d"))
    {
        ProjectSourceKind::Declaration
    } else {
        ProjectSourceKind::Typed
    }
}

pub(crate) fn classify_workspace_source_path(
    path: &Path,
    root: &Path,
    language: ProjectLanguage,
    configured_extension: &str,
    associations: &[ProjectFileAssociation],
) -> ProjectSourceKind {
    let kind = classify_source_path(path, language, configured_extension);
    if kind != ProjectSourceKind::Other {
        return kind;
    }
    match associations
        .iter()
        .find(|association| path_matches_any_root(path, &association.pattern, root))
        .map(|association| association.kind)
    {
        Some(VfsSourceKind::Tua) => typed_source_kind(path),
        Some(VfsSourceKind::Lua) => ProjectSourceKind::Lua,
        Some(VfsSourceKind::Dialogue) => ProjectSourceKind::Dialogue,
        None => kind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_luau_classification_keeps_suffixes_and_definition_roles() {
        for extension in ["tua", "luau", "script"] {
            let file = format!("src/player.{extension}");
            let declaration = format!("src/player.d.{extension}");
            assert_eq!(
                classify_source_path(Path::new(&file), ProjectLanguage::Luau, "script"),
                ProjectSourceKind::Typed
            );
            assert_eq!(
                classify_source_path(Path::new(&declaration), ProjectLanguage::Luau, "script"),
                ProjectSourceKind::Declaration
            );
        }
        assert_eq!(
            classify_source_path(Path::new("src/player.lua"), ProjectLanguage::Luau, "lua"),
            ProjectSourceKind::Lua
        );
        assert_eq!(
            classify_source_path(
                Path::new("src/player.tdialogue"),
                ProjectLanguage::Luau,
                "script"
            ),
            ProjectSourceKind::Dialogue
        );
        assert!(!ProjectSourceKind::Declaration.has_runtime_module());
    }

    #[test]
    fn unmarked_classification_identifies_configured_conversion_inputs() {
        assert_eq!(
            classify_source_path(
                Path::new("src/player.luau"),
                ProjectLanguage::Unmarked,
                "tua"
            ),
            ProjectSourceKind::Other
        );
        assert_eq!(
            classify_source_path(
                Path::new("src/player.lua"),
                ProjectLanguage::Unmarked,
                "lua"
            ),
            ProjectSourceKind::Typed
        );
        assert_eq!(
            classify_source_path(
                Path::new("src/player.d.tua"),
                ProjectLanguage::Unmarked,
                "tua"
            ),
            ProjectSourceKind::Declaration
        );
    }
}
