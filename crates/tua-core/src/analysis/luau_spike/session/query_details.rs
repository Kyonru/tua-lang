//! Owned editor operation results from the retained upstream Frontend.
//! Navigation targets are validated against the same authored snapshot as
//! ordinary semantic facts; generated declarations need real provenance.

use super::{
    transport, LuauBytePosition, LuauError, LuauProjectInput, LuauQueryResult, LuauSnapshotStamp,
    LuauSpan, LuauStatus,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const MAX_LOCATIONS: usize = 512;
const MAX_SIGNATURES: usize = 64;
const MAX_PARAMETERS: usize = 128;
const MAX_LABEL_BYTES: usize = 8192;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauEditorOperation {
    Definition,
    TypeDefinition,
    Signature,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauEditorLocation {
    pub module: PathBuf,
    pub span: LuauSpan,
    /// A direct require targets the real module entry, not an arbitrary
    /// zero-width symbol declaration. Other targets must have real spans.
    #[serde(default)]
    pub module_entry: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauOmittedEditorLocation {
    pub module: Option<PathBuf>,
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauParameter {
    pub label: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauSignature {
    pub label: String,
    pub parameters: Vec<LuauParameter>,
    pub active_parameter: Option<usize>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum LuauQueryDetails {
    Definition {
        locations: Vec<LuauEditorLocation>,
        #[serde(rename = "omittedTargets", default)]
        omitted_targets: Vec<LuauOmittedEditorLocation>,
    },
    TypeDefinition {
        locations: Vec<LuauEditorLocation>,
        #[serde(rename = "omittedTargets", default)]
        omitted_targets: Vec<LuauOmittedEditorLocation>,
    },
    Signature {
        signatures: Vec<LuauSignature>,
        #[serde(rename = "activeSignature")]
        active_signature: Option<usize>,
        #[serde(rename = "activeParameter")]
        active_parameter: Option<usize>,
    },
}

impl LuauQueryDetails {
    pub fn operation(&self) -> LuauEditorOperation {
        match self {
            Self::Definition { .. } => LuauEditorOperation::Definition,
            Self::TypeDefinition { .. } => LuauEditorOperation::TypeDefinition,
            Self::Signature { .. } => LuauEditorOperation::Signature,
        }
    }
}

fn valid_text(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_LABEL_BYTES
}

fn validate_signatures(
    signatures: &[LuauSignature],
    active_signature: Option<usize>,
    active_parameter: Option<usize>,
) -> Result<(), LuauError> {
    if signatures.len() > MAX_SIGNATURES {
        return Err(transport("native editor signature limit exceeded"));
    }
    for signature in signatures {
        if !valid_text(&signature.label)
            || signature.parameters.len() > MAX_PARAMETERS
            || signature
                .parameters
                .iter()
                .any(|parameter| !valid_text(&parameter.label))
            || signature
                .active_parameter
                .is_some_and(|index| index >= signature.parameters.len())
        {
            return Err(transport("invalid native signature information"));
        }
    }
    match active_signature {
        Some(index) => {
            let active = signatures
                .get(index)
                .ok_or_else(|| transport("native active signature index outside result"))?;
            if active_parameter != active.active_parameter {
                return Err(transport("inconsistent native active parameter"));
            }
        }
        None if active_parameter.is_some() => {
            return Err(transport(
                "active parameter without native active signature",
            ));
        }
        None => {}
    }
    Ok(())
}

fn remap_locations(
    locations: &mut Vec<LuauEditorLocation>,
    omitted: &mut Vec<LuauOmittedEditorLocation>,
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    if locations.len() > MAX_LOCATIONS
        || omitted.len() > MAX_LOCATIONS
        || omitted.iter().any(|target| !valid_text(&target.reason))
    {
        return Err(transport("native editor location/omission limit exceeded"));
    }
    let hosts = input
        .host_modules
        .iter()
        .map(|host| (&host.module, host.analysis_source.as_ref()))
        .collect::<BTreeMap<_, _>>();
    let overrides = input
        .source_overrides
        .iter()
        .map(|projection| (&projection.module, projection))
        .collect::<BTreeMap<_, _>>();

    // The omission message is informative, not an authorized navigation
    // path. Do not expose an unowned module identity supplied by native.
    for target in omitted.iter_mut() {
        if target.module.as_ref().is_some_and(|module| {
            !hosts.contains_key(module) && stamp.source_version(module).is_none()
        }) {
            target.module = None;
        }
    }
    let module_entry = LuauSpan {
        start: LuauBytePosition(0, 0),
        end: LuauBytePosition(0, 0),
    };
    let mut authored = Vec::with_capacity(locations.len());
    let mut identities = BTreeSet::new();
    for mut target in locations.drain(..) {
        let source = if let Some(source) = hosts.get(&target.module) {
            *source
        } else if let Some(projection) = overrides.get(&target.module) {
            projection.analysis_source.as_ref()
        } else {
            if stamp.source_version(&target.module).is_none() {
                return Err(transport("native editor target names a foreign module"));
            }
            input
                .snapshot
                .source(&target.module)
                .ok_or_else(|| transport("native editor target has no captured source"))?
        };
        if (target.module_entry && target.span != module_entry)
            || (!target.module_entry && target.span.start >= target.span.end)
            || target.span.to_source_span(source).is_none()
        {
            return Err(transport("invalid native editor target source coordinates"));
        }
        if hosts.contains_key(&target.module) {
            omitted.push(LuauOmittedEditorLocation {
                module: Some(target.module),
                reason: "Trusted host interface has no authored navigation document".into(),
            });
            continue;
        }
        if let Some(projection) = overrides.get(&target.module) {
            if let Some(span) = if target.module_entry {
                Some(module_entry)
            } else {
                projection.map_generated_span(input.snapshot, target.span)
            } {
                target.module = projection.authored_path.clone();
                target.span = span;
            } else {
                omitted.push(LuauOmittedEditorLocation {
                    module: Some(projection.authored_path.clone()),
                    reason: "Generated LuaCATS declaration has no unique authored origin".into(),
                });
                continue;
            }
        }
        let authored_source = input
            .snapshot
            .source(&target.module)
            .ok_or_else(|| transport("native editor target remapped to a missing source"))?;
        if target.span.to_source_span(authored_source).is_none() {
            return Err(transport(
                "invalid remapped authored editor target coordinates",
            ));
        }
        if identities.insert((target.module.clone(), target.span, target.module_entry)) {
            authored.push(target);
        }
    }
    if omitted.len() > MAX_LOCATIONS {
        return Err(transport("native editor target omissions exceed limit"));
    }
    *locations = authored;
    Ok(())
}

pub(super) fn validate_and_remap(
    result: &mut [LuauQueryResult],
    status: LuauStatus,
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    if status != LuauStatus::Checked {
        // Ordinary query result validation separately forbids all facts on
        // failed analysis. There are no editor details to remap.
        return Ok(());
    }
    let operations = input
        .queries
        .iter()
        .map(|query| (query.id.as_str(), query.operation))
        .collect::<BTreeMap<_, _>>();
    for query in result {
        let expected = operations
            .get(query.id.as_str())
            .ok_or_else(|| transport("unexpected native editor query ID"))?;
        if query.details.as_ref().map(LuauQueryDetails::operation) != *expected {
            return Err(transport("native editor operation did not match request"));
        }
        match query.details.as_mut() {
            Some(
                LuauQueryDetails::Definition {
                    locations,
                    omitted_targets,
                }
                | LuauQueryDetails::TypeDefinition {
                    locations,
                    omitted_targets,
                },
            ) => remap_locations(locations, omitted_targets, input, stamp)?,
            Some(LuauQueryDetails::Signature {
                signatures,
                active_signature,
                active_parameter,
            }) => validate_signatures(signatures, *active_signature, *active_parameter)?,
            None => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luau_editor_signature_validation_rejects_fabricated_indices() {
        let signature = LuauSignature {
            label: "(value: number) -> number".into(),
            parameters: vec![LuauParameter {
                label: "value: number".into(),
            }],
            active_parameter: Some(0),
        };
        assert!(validate_signatures(&[signature.clone()], Some(0), Some(0)).is_ok());
        assert!(validate_signatures(&[signature.clone()], Some(1), Some(0)).is_err());
        assert!(validate_signatures(&[signature.clone()], Some(0), Some(1)).is_err());
        assert!(validate_signatures(&[signature], None, Some(0)).is_err());
    }
    #[test]
    fn luau_editor_locations_reject_foreign_modules_and_remap_only_exact_authored_origins() {
        use super::super::{LuauAnalysisSourceOverride, LuauProjectionOrigin, LuauSettings};
        use crate::vfs::{VfsSourceKind, VirtualFileSystem};
        use std::sync::Arc;

        let entry = PathBuf::from("src/main.luau");
        let dependency = PathBuf::from("src/legacy.lua");
        let authored = "-- 🧪\r\nfunction original(value) end\r\n";
        let generated =
            "local function projected(value: number): number\n  error(\"analysis only\")\nend\n";
        let mut vfs = VirtualFileSystem::default();
        vfs.set_disk_file(&entry, "return 1\n", VfsSourceKind::Tua);
        vfs.set_disk_file(&dependency, authored, VfsSourceKind::Lua);
        let snapshot = vfs.snapshot();
        let stamp = LuauSnapshotStamp {
            revision: 1,
            source_versions: Arc::new(
                snapshot
                    .files()
                    .map(|file| (file.path().to_path_buf(), file.version()))
                    .collect(),
            ),
        };
        let origin_start = authored.find("original").unwrap();
        let generated_start = generated.find("projected").unwrap();
        let projection = LuauAnalysisSourceOverride {
            module: dependency.clone(),
            authored_path: dependency.clone(),
            authored_version: snapshot.source_version(&dependency).unwrap(),
            analysis_source: Arc::from(generated),
            origins: Arc::new(vec![LuauProjectionOrigin {
                authored: origin_start..origin_start + "original".len(),
                generated: generated_start..generated_start + "projected".len(),
            }]),
        };
        let paths = [entry.clone(), dependency.clone()];
        let overrides = [projection];
        let settings = LuauSettings::default();
        let input = LuauProjectInput {
            revision: 1,
            snapshot: &snapshot,
            source_paths: &paths,
            source_overrides: &overrides,
            host_modules: &[],
            allow_incomplete: false,
            edges: &[],
            unresolved_requires: &[],
            definitions: "",
            settings: &settings,
            entry: &entry,
            queries: &[],
        };
        let location = |module: PathBuf, start: u32, end: u32| LuauEditorLocation {
            module,
            span: LuauSpan {
                start: LuauBytePosition(0, start),
                end: LuauBytePosition(0, end),
            },
            module_entry: false,
        };
        let mut targets = vec![
            location(
                dependency.clone(),
                generated_start as u32,
                (generated_start + 9) as u32,
            ),
            location(dependency.clone(), 0, 5), // generated glue has no origin
        ];
        let mut omitted = Vec::new();
        remap_locations(&mut targets, &mut omitted, &input, &stamp).unwrap();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].module, dependency);
        assert_eq!(targets[0].span.start, LuauBytePosition(1, 9));
        assert_eq!(targets[0].span.end, LuauBytePosition(1, 17));
        assert_eq!(omitted.len(), 1);
        let mut foreign = vec![location(PathBuf::from("src/foreign.lua"), 0, 1)];
        assert!(remap_locations(&mut foreign, &mut Vec::new(), &input, &stamp).is_err());

        // Ordinary targets must not split UTF-8 code units.
        let mut invalid = vec![LuauEditorLocation {
            module: entry.clone(),
            span: LuauSpan {
                start: LuauBytePosition(0, 0),
                end: LuauBytePosition(0, 100),
            },
            module_entry: false,
        }];
        assert!(remap_locations(&mut invalid, &mut Vec::new(), &input, &stamp).is_err());
    }
}
