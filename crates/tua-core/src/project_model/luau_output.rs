//! Source-backed output ownership for Lua, Luau and Dialogue projects.
//! The plan identifies collisions before lowering or filesystem writes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{ProjectSourceKind, ProjectWorkspace};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedLuauOutput {
    pub source: PathBuf,
    pub output: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LuauOutputConflict {
    pub outputs: Vec<PathBuf>,
    pub sources: Vec<PathBuf>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LuauOutputPlan {
    pub outputs: Vec<PlannedLuauOutput>,
    pub conflicts: Vec<LuauOutputConflict>,
}

impl ProjectWorkspace {
    /// The callers supply actual discovered authored inputs and generated
    /// reservations, after the existing in-place owned-output exclusion
    /// policy. This function never copies, creates, or removes files.
    pub fn plan_luau_outputs(
        &self,
        source_paths: impl IntoIterator<Item = PathBuf>,
        reservations: impl IntoIterator<Item = PlannedLuauOutput>,
    ) -> Result<LuauOutputPlan, String> {
        let mut outputs = Vec::new();
        for source in source_paths.into_iter().map(crate::normalize_path) {
            if self.is_type_library_path(&source) || self.is_ignored(&source) {
                continue;
            }
            if let Some(diagnostic) = self.luau_adoption_diagnostic(&source) {
                return Err(format!("{}: {}", source.display(), diagnostic.message));
            }
            let role = self.source_classification(&source);
            if matches!(
                role,
                ProjectSourceKind::Declaration | ProjectSourceKind::Configuration
            ) {
                continue;
            }
            if role == ProjectSourceKind::Lua
                && self
                    .analysis_output_roots()
                    .iter()
                    .any(|root| source.starts_with(root))
            {
                // Authored output-only Lua is an input for analysis and
                // reserves its existing runtime path, never copied/emitted.
                outputs.push(PlannedLuauOutput {
                    source: source.clone(),
                    output: source,
                });
                continue;
            }
            let mirrored = self.luau_mirrored_output(&source).ok_or_else(|| {
                format!(
                    "Source {} is not within a configured source root",
                    source.display()
                )
            })?;
            let compiled = matches!(role, ProjectSourceKind::Typed | ProjectSourceKind::Dialogue);
            let primary = if compiled {
                mirrored.with_extension("lua")
            } else {
                mirrored
            };
            let mut destinations = vec![primary];
            if compiled && source == self.configured_main_source_path() {
                let entry = self.primary_output_root().join("main.lua");
                if !destinations.contains(&entry) {
                    destinations.push(entry);
                }
            }
            for output in destinations {
                if compiled && self.config().emit_maps {
                    for extension in ["lua.map", "lua.map.json"] {
                        outputs.push(PlannedLuauOutput {
                            source: source.clone(),
                            output: output.with_extension(extension),
                        });
                    }
                }
                outputs.push(PlannedLuauOutput {
                    source: source.clone(),
                    output,
                });
            }
        }
        outputs.extend(reservations.into_iter().map(|output| PlannedLuauOutput {
            source: crate::normalize_path(output.source),
            output: crate::normalize_path(output.output),
        }));
        outputs.sort_by(|left, right| {
            left.output
                .cmp(&right.output)
                .then(left.source.cmp(&right.source))
        });
        outputs.dedup();
        // Use a portable case-insensitive identity even on a case-sensitive
        // host: a project that only works on one filesystem is not a valid
        // cross-platform output layout.
        let mut owners: BTreeMap<String, Vec<&PlannedLuauOutput>> = BTreeMap::new();
        for output in &outputs {
            let key = output
                .output
                .to_string_lossy()
                .replace('\\', "/")
                .to_lowercase();
            owners.entry(key).or_default().push(output);
        }
        let conflicts = owners
            .into_values()
            .filter(|owners| owners.len() > 1)
            .map(|owners| {
                let mut outputs = owners
                    .iter()
                    .map(|owner| owner.output.clone())
                    .collect::<Vec<_>>();
                outputs.sort();
                outputs.dedup();
                let mut sources = owners
                    .iter()
                    .map(|owner| owner.source.clone())
                    .collect::<Vec<_>>();
                sources.sort();
                sources.dedup();
                LuauOutputConflict { outputs, sources }
            })
            .collect();
        Ok(LuauOutputPlan { outputs, conflicts })
    }

    fn luau_mirrored_output(&self, source: &Path) -> Option<PathBuf> {
        if let Some(root) = self.test_source_root() {
            if let Ok(relative) = source.strip_prefix(root) {
                return Some(
                    self.primary_output_root()
                        .join("__tua_tests__")
                        .join(relative),
                );
            }
        }
        let root = self
            .source_roots()
            .iter()
            .filter(|root| source.starts_with(root))
            .max_by_key(|root| root.components().count())?;
        Some(crate::normalize_path(
            self.primary_output_root()
                .join(source.strip_prefix(root).ok()?),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LoadedConfig, ProjectConfig, ProjectLanguage};

    #[test]
    fn output_planning_admits_unmarked_lua_and_dialogue_with_typed_adoption_fence() {
        let workspace = ProjectWorkspace::from_loaded(
            "game",
            LoadedConfig {
                path: "game/tua.toml".into(),
                config: ProjectConfig::default(),
                found: true,
            },
        );
        let source = workspace.primary_source_root();
        let output = workspace.primary_output_root();
        let plan = workspace
            .plan_luau_outputs(
                [
                    source.join("main.lua"),
                    source.join("greeting.tdialogue"),
                    source.join(".luaurc"),
                ],
                [],
            )
            .unwrap();
        assert!(plan.conflicts.is_empty());
        for name in ["main.lua", "greeting.lua"] {
            let expected = output.join(name);
            assert!(plan.outputs.iter().any(|file| file.output == expected));
        }
        assert!(plan
            .outputs
            .iter()
            .all(|file| !file.output.ends_with(".luaurc")));

        for suffix in ["tua", "luau"] {
            let typed = source.join(format!("module.{suffix}"));
            let error = workspace
                .plan_luau_outputs([typed.clone()], [])
                .unwrap_err();
            assert!(error.contains(&typed.display().to_string()), "{error}");
            assert!(error.contains("requires explicit Luau adoption"), "{error}");
        }
    }

    #[test]
    fn luau_output_plan_covers_typed_suffixes_plain_lua_maps_and_portable_case_collisions() {
        let config = ProjectConfig {
            language: ProjectLanguage::Luau,
            main: PathBuf::from("boot/main.luau"),
            ..ProjectConfig::default()
        };
        let workspace = ProjectWorkspace::from_loaded(
            "game",
            LoadedConfig {
                path: "game/tua.toml".into(),
                found: true,
                config,
            },
        );
        let paths = [
            "game/src/boot/main.luau",
            "game/src/player.tua",
            "game/src/player.luau",
            "game/src/player.lua",
            "game/src/Player.lua",
            "game/src/main.lua",
            "game/src/types.d.luau",
            "game/src/boot/main.lua.map.json",
        ]
        .map(PathBuf::from);
        let plan = workspace
            .plan_luau_outputs(
                paths,
                [PlannedLuauOutput {
                    source: "generated/shader.lua".into(),
                    output: "game/build/Player.lua".into(),
                }],
            )
            .unwrap();
        assert!(!plan
            .outputs
            .iter()
            .any(|output| output.source.ends_with("types.d.luau")));
        assert!(plan
            .outputs
            .iter()
            .any(|output| output.output.ends_with("main.lua.map")));
        assert!(plan
            .conflicts
            .iter()
            .any(|conflict| conflict.sources.len() == 5));
        assert!(plan.conflicts.iter().any(|conflict| conflict
            .outputs
            .iter()
            .any(|path| path.ends_with("main.lua.map.json"))));
        assert!(plan.conflicts.iter().any(|conflict| conflict
            .outputs
            .iter()
            .any(|path| path.ends_with("main.lua"))));
    }
}
