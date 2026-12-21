//! Owned editor operation results from the retained upstream Frontend.
//! Navigation targets are validated against the same authored snapshot as
//! ordinary semantic facts; generated declarations need real provenance.

use super::completion_details::{attach_completion_documentation, validate_completion_metadata};
use super::document_details::{
    validate_document_symbols, validate_folding_ranges, validate_inlay_hints,
    validate_selection_ranges, LuauDocumentSymbol, LuauFoldingRange, LuauInlayHint,
};
use super::member_usage_details::validate_member_context;
use super::require_completion_details::validate_require_completion_context;
#[path = "call_hierarchy_details.rs"]
mod call_hierarchy_details;
#[path = "code_action_details.rs"]
mod code_action_details;
#[path = "import_source.rs"]
mod import_source;
pub use code_action_details::*;
use code_action_details::{
    validate_asset_helper_rewrites, validate_code_actions, validate_expression_refactors,
    validate_local_annotations, validate_missing_love_callbacks, validate_named_table_aliases,
};
#[path = "type_import_details.rs"]
mod type_import_details;
pub use type_import_details::*;
use type_import_details::{
    valid_import_candidates, validate_existing_type_imports, validate_missing_types,
    validate_type_import_completion_context, validate_type_import_contracts,
    validate_value_import_context, validate_value_import_contracts,
};
#[path = "code_lens_details.rs"]
mod code_lens_details;
use code_lens_details::validate_code_lenses;
pub use code_lens_details::*;
#[path = "reference_category_details.rs"]
mod reference_category_details;
pub use reference_category_details::*;
#[path = "model_details.rs"]
mod model_details;
pub use model_details::*;
use model_details::{validate_model_facts, validate_module_exports};
#[path = "pool_editor_details.rs"]
mod pool_editor_details;
pub use pool_editor_details::*;
#[path = "semantic_details.rs"]
mod semantic_details;
use super::{
    transport, LuauBytePosition, LuauError, LuauProjectInput, LuauQueryResult, LuauSnapshotStamp,
    LuauSpan, LuauStatus,
};
use crate::SourceSpan;
pub use call_hierarchy_details::*;
use call_hierarchy_details::{validate_hierarchy_edges, validate_prepare_items};
pub use semantic_details::*;
use semantic_details::{validate_document_highlights, validate_semantic_tokens};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const MAX_LOCATIONS: usize = 512;
const MAX_SIGNATURES: usize = 64;
const MAX_PARAMETERS: usize = 128;
const MAX_PARAMETER_TAG_BYTES: usize = 4096;
const MAX_LABEL_BYTES: usize = 8192;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauEditorOperation {
    Definition,
    TypeDefinition,
    Implementation,
    Signature,
    References,
    PrepareRename,
    Rename,
    DocumentSymbols,
    FoldingRanges,
    SelectionRange,
    InlayHints,
    SemanticTokens,
    DocumentHighlights,
    CallHierarchyPrepare,
    CallHierarchyIncoming,
    CallHierarchyOutgoing,
    CodeActions,
    TypeImports,
    ValueImports,
    SignalGraph,
    AudioGraph,
    ObjectPoolGraph,
    EcsGraph,
    I18nUses,
    AssetProject,
    Inspect,
    CodeLenses,
    ModelFacts,
    ModuleExports,
    EmissionAnnotations,
    ExplainType,
    DialogueRegistry,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LuauEditorOptions {
    pub include_declaration: Option<bool>,
    pub new_name: Option<String>,
    pub range: Option<SourceSpan>,
    pub import_candidates: Vec<LuauImportCandidate>,
}

impl LuauEditorOptions {
    pub(super) fn validate(
        operation: Option<LuauEditorOperation>,
        options: Option<&Self>,
    ) -> Result<(), LuauError> {
        use LuauEditorOperation::*;
        let empty = options.is_none_or(|options| {
            options.include_declaration.is_none()
                && options.new_name.is_none()
                && options.range.is_none()
                && options.import_candidates.is_empty()
        });
        let valid = match operation {
            Some(References) => options.is_some_and(|options| {
                options.include_declaration.is_some()
                    && options.new_name.is_none()
                    && options.range.is_none()
                    && options.import_candidates.is_empty()
            }),
            Some(Rename) => options.is_some_and(|options| {
                options.include_declaration.is_none()
                    && options.range.is_none()
                    && options.import_candidates.is_empty()
                    && options.new_name.as_ref().is_some_and(|name| {
                        !name.is_empty() && name.len() <= 1024 && !name.contains('\0')
                    })
            }),
            Some(InlayHints | SemanticTokens | CodeActions) => options.is_none_or(|options| {
                options.include_declaration.is_none()
                    && options.new_name.is_none()
                    && options.import_candidates.is_empty()
            }),
            Some(TypeImports | ValueImports) => options.is_some_and(|options| {
                options.include_declaration.is_none()
                    && options.new_name.is_none()
                    && options.range.is_none()
                    && valid_import_candidates(&options.import_candidates)
            }),
            _ => empty,
        };
        valid
            .then_some(())
            .ok_or_else(|| super::invalid("invalid editor operation options"))
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin_documentation: Option<LuauBuiltinDocumentation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    love_documentation: Option<LuauLoveSignatureDocumentation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    authored_parameter_tags: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct LuauLoveSignatureDocumentation {
    target: String,
    variant: usize,
}

pub(super) fn valid_love_target(target: &str) -> bool {
    let identifier = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    };
    if target.len() > 192 {
        return false;
    }
    if let Some((owner, method)) = target.split_once(':') {
        return identifier(owner) && identifier(method);
    }
    if let Some((module, name)) = target
        .strip_prefix("love.")
        .and_then(|path| path.split_once('.'))
    {
        return identifier(module) && identifier(name);
    }
    false
}

impl LuauSignature {
    fn love_signature(&self) -> Option<&'static crate::lua::LuaSignature> {
        let reference = self.love_documentation.as_ref()?;
        let signature = crate::love_api_signatures::signatures_for_target(&reference.target)?
            .get(reference.variant)?;
        let matches =
            signature.parameters.len() == self.parameters.len()
                && signature.parameters.iter().zip(&self.parameters).all(
                    |(documented, checked)| {
                        documented
                            .label
                            .split_once(':')
                            .map(|(name, _)| name.trim_end_matches('?'))
                            == checked.label.split_once(':').map(|(name, _)| name)
                    },
                );
        matches.then_some(signature)
    }

    pub fn documentation(&self) -> Option<&'static str> {
        self.builtin_documentation
            .and_then(LuauBuiltinDocumentation::markdown)
            .or_else(|| {
                self.love_signature()
                    .map(|signature| signature.documentation)
            })
            .filter(|documentation| !documentation.is_empty())
    }

    pub fn parameter_documentation(&self) -> impl Iterator<Item = Option<String>> + '_ {
        let signature = self.love_signature();
        let mut authored: BTreeMap<String, Option<String>> = BTreeMap::new();
        if !self.authored_parameter_tags.is_empty() {
            let comments = self.authored_parameter_tags.join("\n");
            let parsed = crate::parse_lua_doc_annotations("signature.lua", comments);
            for annotation in parsed.annotations {
                if let crate::LuaDocAnnotationKind::Param(parameter) = annotation.kind {
                    authored
                        .entry(parameter.name)
                        .and_modify(|documentation| *documentation = None)
                        .or_insert(annotation.documentation);
                }
            }
        }
        self.parameters
            .iter()
            .enumerate()
            .map(move |(index, parameter)| {
                let catalog = signature
                    .and_then(|signature| signature.parameters.get(index))
                    .map(|parameter| parameter.documentation)
                    .filter(|documentation| !documentation.is_empty());
                catalog.map(str::to_owned).or_else(|| {
                    let (name, _) = parameter.label.split_once(": ")?;
                    self.builtin_documentation
                        .and_then(|documentation| documentation.parameter(name))
                        .map(str::to_owned)
                        .or_else(|| authored.remove(name).flatten())
                })
            })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauBuiltinDocumentation {
    SaveContract,
    SaveDefaults,
    Scene3dModule,
    Scene3dWorld,
    Scene3dAddBox,
    Scene3dRaycast,
}

impl LuauBuiltinDocumentation {
    pub fn markdown(self) -> Option<&'static str> {
        match self {
            Self::SaveContract => crate::save::builder_documentation("contract"),
            Self::SaveDefaults => crate::save::contract_method_documentation("defaults"),
            Self::Scene3dModule | Self::Scene3dWorld => {
                Some(crate::builtin_module::SCENE3D.documentation)
            }
            Self::Scene3dAddBox | Self::Scene3dRaycast => None,
        }
    }

    fn parameter(self, name: &str) -> Option<&'static str> {
        let declared_type = match (self, name) {
            (Self::Scene3dAddBox, "spec") => "SceneSolidPlacement",
            (Self::Scene3dRaycast, "ray") => "SceneRay",
            (Self::Scene3dRaycast, "maxDistance") => "SceneRayDistance",
            _ => return None,
        };
        crate::builtin_module::scene3d_type_documentation(declared_type)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauEditorTextEdit {
    pub location: LuauEditorLocation,
    pub new_text: String,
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
    Implementation {
        locations: Vec<LuauEditorLocation>,
        #[serde(rename = "omittedTargets", default)]
        omitted_targets: Vec<LuauOmittedEditorLocation>,
    },
    References {
        locations: Vec<LuauEditorLocation>,
        #[serde(rename = "omittedTargets", default)]
        omitted_targets: Vec<LuauOmittedEditorLocation>,
        #[serde(default)]
        category: Option<LuauReferenceCategory>,
    },
    PrepareRename {
        target: Option<LuauEditorLocation>,
        placeholder: Option<String>,
        omission: Option<String>,
    },
    Rename {
        edits: Vec<LuauEditorTextEdit>,
        #[serde(rename = "oldName")]
        old_name: Option<String>,
        omission: Option<String>,
    },
    DocumentSymbols {
        symbols: Vec<LuauDocumentSymbol>,
    },
    FoldingRanges {
        ranges: Vec<LuauFoldingRange>,
    },
    SelectionRange {
        ranges: Vec<LuauSpan>,
    },
    InlayHints {
        hints: Vec<LuauInlayHint>,
    },
    SemanticTokens {
        tokens: Vec<LuauSemanticToken>,
    },
    DocumentHighlights {
        highlights: Vec<LuauDocumentHighlight>,
        omission: Option<String>,
    },
    CallHierarchyPrepare {
        items: Vec<LuauCallHierarchyItem>,
    },
    CallHierarchyIncoming {
        selected: Option<LuauCallHierarchyItem>,
        calls: Vec<LuauCallHierarchyEdge>,
        omission: Option<String>,
    },
    CallHierarchyOutgoing {
        selected: Option<LuauCallHierarchyItem>,
        calls: Vec<LuauCallHierarchyEdge>,
        omission: Option<String>,
    },
    SignalGraph {},
    AudioGraph {},
    ObjectPoolGraph {},
    EcsGraph {},
    I18nUses {},
    AssetProject {},
    Inspect {},
    DialogueRegistry {
        facts: crate::analysis::luau_dialogue_contracts::LuauDialogueContracts,
    },
    CodeLenses {
        lenses: Vec<LuauCodeLensFact>,
    },
    ExplainType {
        fact: Option<LuauTypeExplanationFact>,
    },
    ModuleExports {
        exports: Vec<String>,
        #[serde(rename = "typeExports")]
        type_exports: Vec<String>,
        #[serde(rename = "exportDetails")]
        export_details: Vec<LuauModelExport>,
        coverage: LuauModelExportCoverage,
    },
    EmissionAnnotations {
        aliases: Vec<LuauEmissionAlias>,
        exports: Vec<LuauEmissionType>,
        #[serde(rename = "returnSpan")]
        return_span: Option<LuauSpan>,
    },
    ModelFacts {
        bindings: Vec<LuauModelBinding>,
        exports: Vec<String>,
        #[serde(rename = "typeExports")]
        type_exports: Vec<String>,
        #[serde(rename = "exportDetails")]
        export_details: Vec<LuauModelExport>,
        coverage: LuauModelExportCoverage,
        #[serde(rename = "authoredBindings")]
        authored_bindings: bool,
        symbols: Vec<LuauDocumentSymbol>,
    },
    CodeActions {
        actions: Vec<LuauCodeAction>,
        omission: Option<String>,
        #[serde(rename = "missingTypes", default)]
        missing_types: Vec<LuauMissingType>,
        #[serde(rename = "poolWraps", default)]
        pool_wraps: Vec<LuauPoolWrap>,
        #[serde(rename = "missingLoveCallbacks", default)]
        missing_love_callbacks: Vec<LuauMissingLoveCallback>,
        #[serde(rename = "localAnnotations", default)]
        local_annotations: Vec<LuauLocalAnnotation>,
        #[serde(rename = "assetHelperRewrites", default)]
        asset_helper_rewrites: Vec<LuauAssetHelperRewrite>,
        #[serde(rename = "namedTableAliases", default)]
        named_table_aliases: Vec<LuauNamedTableAlias>,
        #[serde(rename = "expressionRefactors", default)]
        expression_refactors: Vec<LuauExpressionRefactor>,
    },
    TypeImports {
        contracts: Vec<LuauImportCandidate>,
    },
    ValueImports {
        contracts: Vec<LuauValueImport>,
        incomplete: bool,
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
            Self::Implementation { .. } => LuauEditorOperation::Implementation,
            Self::Signature { .. } => LuauEditorOperation::Signature,
            Self::References { .. } => LuauEditorOperation::References,
            Self::PrepareRename { .. } => LuauEditorOperation::PrepareRename,
            Self::Rename { .. } => LuauEditorOperation::Rename,
            Self::DocumentSymbols { .. } => LuauEditorOperation::DocumentSymbols,
            Self::FoldingRanges { .. } => LuauEditorOperation::FoldingRanges,
            Self::SelectionRange { .. } => LuauEditorOperation::SelectionRange,
            Self::InlayHints { .. } => LuauEditorOperation::InlayHints,
            Self::SemanticTokens { .. } => LuauEditorOperation::SemanticTokens,
            Self::DocumentHighlights { .. } => LuauEditorOperation::DocumentHighlights,
            Self::CallHierarchyPrepare { .. } => LuauEditorOperation::CallHierarchyPrepare,
            Self::CallHierarchyIncoming { .. } => LuauEditorOperation::CallHierarchyIncoming,
            Self::CallHierarchyOutgoing { .. } => LuauEditorOperation::CallHierarchyOutgoing,
            Self::CodeActions { .. } => LuauEditorOperation::CodeActions,
            Self::TypeImports { .. } => LuauEditorOperation::TypeImports,
            Self::ValueImports { .. } => LuauEditorOperation::ValueImports,
            Self::SignalGraph {} => LuauEditorOperation::SignalGraph,
            Self::AudioGraph {} => LuauEditorOperation::AudioGraph,
            Self::ObjectPoolGraph {} => LuauEditorOperation::ObjectPoolGraph,
            Self::EcsGraph {} => LuauEditorOperation::EcsGraph,
            Self::I18nUses {} => LuauEditorOperation::I18nUses,
            Self::AssetProject {} => LuauEditorOperation::AssetProject,
            Self::Inspect {} => LuauEditorOperation::Inspect,
            Self::CodeLenses { .. } => LuauEditorOperation::CodeLenses,
            Self::ModelFacts { .. } => LuauEditorOperation::ModelFacts,
            Self::ModuleExports { .. } => LuauEditorOperation::ModuleExports,
            Self::EmissionAnnotations { .. } => LuauEditorOperation::EmissionAnnotations,
            Self::ExplainType { .. } => LuauEditorOperation::ExplainType,
            Self::DialogueRegistry { .. } => LuauEditorOperation::DialogueRegistry,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauEmissionType {
    pub name: String,
    #[serde(rename = "type")]
    pub type_label: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauEmissionAlias {
    #[serde(flatten)]
    pub label: LuauEmissionType,
    pub span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauTypeExplanationFact {
    pub selection: LuauEditorLocation,
    #[serde(rename = "type")]
    pub ty: String,
    pub is_any: bool,
    pub expected_type: Option<String>,
    pub binding_type: Option<String>,
    pub locations: Vec<LuauEditorLocation>,
    pub explicit_any_receiver: Option<LuauEditorLocation>,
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
            || signature.authored_parameter_tags.len() > MAX_SIGNATURES
            || signature
                .authored_parameter_tags
                .iter()
                .map(|tag| tag.len() + 1)
                .sum::<usize>()
                > MAX_PARAMETER_TAG_BYTES
            || signature
                .authored_parameter_tags
                .iter()
                .any(|tag| !tag.starts_with("---@param") || tag.contains(['\r', '\n']))
            || signature
                .parameters
                .iter()
                .any(|parameter| !valid_text(&parameter.label))
            || signature
                .active_parameter
                .is_some_and(|index| index >= signature.parameters.len())
            || signature
                .love_documentation
                .as_ref()
                .is_some_and(|reference| {
                    !valid_love_target(&reference.target) || reference.variant >= MAX_SIGNATURES
                })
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

fn exact_symbol_text<'a>(
    location: &LuauEditorLocation,
    input: &LuauProjectInput<'a>,
    stamp: &LuauSnapshotStamp,
) -> Option<&'a str> {
    if location.module_entry
        || location.span.start.0 != location.span.end.0
        || location.span.start >= location.span.end
        || input
            .source_overrides
            .iter()
            .any(|projection| projection.module == location.module)
        || stamp.source_version(&location.module).is_none()
    {
        return None;
    }
    let source = input.snapshot.source(&location.module)?;
    super::line_at(source, location.span.start.0 as usize + 1)?
        .get(location.span.start.1 as usize..location.span.end.1 as usize)
}

fn validate_rename_target(
    target: Option<&LuauEditorLocation>,
    placeholder: Option<&str>,
    omission: Option<&str>,
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    match (target, placeholder, omission) {
        (None, None, Some(reason)) if valid_text(reason) => Ok(()),
        (Some(target), Some(name), None)
            if valid_text(name) && exact_symbol_text(target, input, stamp) == Some(name) =>
        {
            Ok(())
        }
        _ => Err(transport(
            "invalid native prepare-rename target or omission",
        )),
    }
}

fn validate_rename_edits(
    edits: &[LuauEditorTextEdit],
    old_name: Option<&str>,
    omission: Option<&str>,
    new_name: Option<&str>,
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    if let Some(reason) = omission {
        return (valid_text(reason) && edits.is_empty() && old_name.is_none())
            .then_some(())
            .ok_or_else(|| transport("unqualified native rename returned edits"));
    }
    let old_name = old_name
        .filter(|name| valid_text(name))
        .ok_or_else(|| transport("missing native rename symbol"))?;
    let new_name =
        new_name.ok_or_else(|| transport("native rename lacks requested replacement"))?;
    if edits.len() > MAX_LOCATIONS || (edits.is_empty() && old_name != new_name) {
        return Err(transport("invalid native rename edit count"));
    }
    let mut by_module: BTreeMap<&PathBuf, Vec<LuauSpan>> = BTreeMap::new();
    for edit in edits {
        if edit.new_text != new_name
            || exact_symbol_text(&edit.location, input, stamp) != Some(old_name)
        {
            return Err(transport(
                "native rename edit does not match exact authored symbol/replacement",
            ));
        }
        by_module
            .entry(&edit.location.module)
            .or_default()
            .push(edit.location.span);
    }
    for spans in by_module.values_mut() {
        spans.sort_unstable();
        if spans.windows(2).any(|pair| pair[0].end > pair[1].start) {
            return Err(transport("overlapping native rename edits"));
        }
    }
    Ok(())
}

pub(super) fn editor_query_range(
    source: &str,
    options: Option<&LuauEditorOptions>,
) -> Result<Option<LuauSpan>, LuauError> {
    let Some(range) = options.and_then(|options| options.range) else {
        return Ok(None);
    };
    let start = LuauBytePosition::from_source_position(source, range.start)
        .ok_or_else(|| super::invalid("editor range start outside authored source"))?;
    let end = LuauBytePosition::from_source_position(source, range.end)
        .ok_or_else(|| super::invalid("editor range end outside authored source"))?;
    if end < start {
        return Err(super::invalid("reversed editor range"));
    }
    Ok(Some(LuauSpan { start, end }))
}

fn valid_hover_documentation(documentation: &str) -> bool {
    !documentation.is_empty()
        && documentation.len() <= 4096
        && !documentation
            .bytes()
            .any(|byte| byte.is_ascii_control() && !matches!(byte, b'\t' | b'\n'))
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
    let source = input
        .snapshot
        .source(input.entry)
        .ok_or_else(|| transport("missing authored editor source"))?;
    let operations = input
        .queries
        .iter()
        .map(|query| (query.id.as_str(), query))
        .collect::<BTreeMap<_, _>>();
    for query in result {
        let expected = operations
            .get(query.id.as_str())
            .ok_or_else(|| transport("unexpected native editor query ID"))?;
        validate_completion_metadata(
            &query.completions,
            &query.completion_metadata,
            expected.complete,
            expected.position,
            source,
        )?;
        attach_completion_documentation(&mut query.completion_metadata, input)?;
        validate_require_completion_context(
            query.require_context.as_ref(),
            expected.complete,
            expected.position,
            source,
        )?;
        validate_member_context(
            query.member_context.as_ref(),
            expected.complete,
            expected.position,
            source,
        )?;
        validate_type_import_completion_context(
            query.type_import_context.as_ref(),
            expected.complete
                && !input
                    .source_overrides
                    .iter()
                    .any(|entry| entry.module == input.entry),
            expected.position,
            source,
        )?;
        if let Some(context) = &query.type_import_context {
            validate_existing_type_imports(
                &context.existing,
                |name| name.starts_with(&context.prefix),
                input,
                stamp,
                false,
            )?;
        }
        if let Some(context) = &query.value_import_context {
            validate_value_import_context(
                context,
                expected.complete
                    && !input
                        .source_overrides
                        .iter()
                        .any(|source| source.module == input.entry),
                expected.position,
                source,
                input,
                stamp,
            )?;
        }
        if let Some(selection) = query.hover_selection {
            let cursor = LuauBytePosition::from_source_position(source, expected.position)
                .ok_or_else(|| transport("invalid native hover cursor"))?;
            if expected.complete
                || expected.operation.is_some()
                || query.ty.is_none()
                || selection.start > cursor
                || cursor > selection.end
                || query.authored_hover_label(source).is_none()
                || input
                    .source_overrides
                    .iter()
                    .any(|entry| entry.module == input.entry)
            {
                return Err(transport("invalid exact authored hover selection"));
            }
        }
        if let Some(declaration) = query.authored_alias_hover.take() {
            if expected.complete
                || expected.operation.is_some()
                || query.hover_selection.is_none()
                || declaration.module_entry
            {
                return Err(transport("invalid authored type alias hover"));
            }
            let mut locations = vec![declaration];
            remap_locations(&mut locations, &mut Vec::new(), input, stamp)?;
            query.authored_alias_hover = locations.pop();
        }
        if let Some(documentation) = &query.documentation {
            if expected.complete
                || !matches!(
                    expected.operation,
                    None | Some(LuauEditorOperation::Definition)
                )
                || query.ty.is_none()
                || documentation.len() > 2048
                || documentation
                    .bytes()
                    .any(|byte| byte.is_ascii_control() && byte != b'\t')
            {
                return Err(transport("invalid checked documentation for editor query"));
            }
        }
        if let Some(documentation) = &query.authored_hover_documentation {
            if expected.complete
                || expected.operation.is_some()
                || query.hover_selection.is_none()
                || query.ty.is_none()
                || !valid_hover_documentation(documentation)
            {
                return Err(transport("invalid authored hover documentation"));
            }
        }
        if let Some(declaration) = query.authored_member_hover.take() {
            if expected.complete
                || expected.operation.is_some()
                || query.hover_selection.is_none()
                || query.ty.is_none()
                || declaration.module_entry
                || declaration.module == input.entry
            {
                return Err(transport("invalid authored member hover"));
            }
            let projection = input
                .source_overrides
                .iter()
                .find(|projection| projection.module == declaration.module);
            let documentation = projection.and_then(|projection| {
                projection.generated_documentation(input.snapshot, declaration.span)
            });
            let mut locations = vec![declaration];
            remap_locations(&mut locations, &mut Vec::new(), input, stamp)?;
            query.authored_member_hover = locations.pop();
            if query.authored_member_hover.is_some() && query.authored_hover_documentation.is_none()
            {
                query.authored_hover_documentation = documentation
                    .filter(|text| valid_hover_documentation(text))
                    .map(|text| text.to_string());
            }
        }
        if query.builtin_documentation.is_some()
            && (expected.complete
                || !matches!(
                    expected.operation,
                    None | Some(LuauEditorOperation::Definition)
                )
                || query.ty.is_none())
        {
            return Err(transport("invalid built-in documentation for editor query"));
        }
        if let Some(target) = query.love_documentation_target.as_deref() {
            if expected.complete
                || !matches!(
                    expected.operation,
                    None | Some(LuauEditorOperation::Definition)
                )
                || query.ty.is_none()
                || !valid_love_target(target)
            {
                return Err(transport(
                    "invalid LÖVE documentation identity for editor query",
                ));
            }
            query.love_catalog_documentation = crate::lua::love_documentation_item(target)
                .map(crate::lua::documentation_with_love_wiki_link)
                .filter(|documentation| !documentation.is_empty());
        }
        if let Some(field) = &query.schema_field {
            if expected.complete
                || !matches!(
                    expected.operation,
                    None | Some(LuauEditorOperation::Definition)
                )
                || !field.validate(source, expected.position)
            {
                return Err(transport("Invalid authored builtin schema field"));
            }
        }
        if query.details.as_ref().map(LuauQueryDetails::operation) != expected.operation {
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
                }
                | LuauQueryDetails::Implementation {
                    locations,
                    omitted_targets,
                }
                | LuauQueryDetails::References {
                    locations,
                    omitted_targets,
                    ..
                },
            ) => remap_locations(locations, omitted_targets, input, stamp)?,
            Some(LuauQueryDetails::Signature {
                signatures,
                active_signature,
                active_parameter,
            }) => validate_signatures(signatures, *active_signature, *active_parameter)?,
            Some(LuauQueryDetails::PrepareRename {
                target,
                placeholder,
                omission,
            }) => validate_rename_target(
                target.as_ref(),
                placeholder.as_deref(),
                omission.as_deref(),
                input,
                stamp,
            )?,
            Some(LuauQueryDetails::Rename {
                edits,
                old_name,
                omission,
            }) => validate_rename_edits(
                edits,
                old_name.as_deref(),
                omission.as_deref(),
                expected
                    .options
                    .as_ref()
                    .and_then(|options| options.new_name.as_deref()),
                input,
                stamp,
            )?,
            Some(LuauQueryDetails::DocumentSymbols { symbols }) => {
                validate_document_symbols(symbols, source)?
            }
            Some(LuauQueryDetails::FoldingRanges { ranges }) => {
                validate_folding_ranges(ranges, source)?
            }
            Some(LuauQueryDetails::SelectionRange { ranges }) => {
                let cursor = LuauBytePosition::from_source_position(source, expected.position)
                    .ok_or_else(|| transport("invalid native selection request cursor"))?;
                validate_selection_ranges(ranges, cursor, source)?;
            }
            Some(LuauQueryDetails::InlayHints { hints }) => validate_inlay_hints(
                hints,
                editor_query_range(source, expected.options.as_ref())?,
                source,
            )?,
            Some(LuauQueryDetails::SemanticTokens { tokens }) => validate_semantic_tokens(
                tokens,
                editor_query_range(source, expected.options.as_ref())?,
                source,
            )?,
            Some(LuauQueryDetails::DocumentHighlights {
                highlights,
                omission,
            }) => validate_document_highlights(highlights, omission.as_deref(), source)?,
            Some(LuauQueryDetails::CallHierarchyPrepare { items }) => {
                validate_prepare_items(items, input, stamp)?
            }
            Some(
                LuauQueryDetails::CallHierarchyIncoming {
                    selected,
                    calls,
                    omission,
                }
                | LuauQueryDetails::CallHierarchyOutgoing {
                    selected,
                    calls,
                    omission,
                },
            ) => validate_hierarchy_edges(
                selected.as_ref(),
                calls,
                omission.as_deref(),
                expected.operation == Some(LuauEditorOperation::CallHierarchyIncoming),
                expected.position,
                input,
                stamp,
            )?,
            Some(
                LuauQueryDetails::SignalGraph {}
                | LuauQueryDetails::AudioGraph {}
                | LuauQueryDetails::ObjectPoolGraph {}
                | LuauQueryDetails::EcsGraph {}
                | LuauQueryDetails::I18nUses {}
                | LuauQueryDetails::AssetProject {}
                | LuauQueryDetails::Inspect {},
            ) => {}
            Some(LuauQueryDetails::DialogueRegistry { facts })
                if !facts.validate(input.snapshot, |path| {
                    input.source_paths.iter().any(|source| source == path)
                }) =>
            {
                return Err(transport(
                    "invalid dialogue registry origin or contract bound",
                ));
            }
            Some(LuauQueryDetails::DialogueRegistry { .. }) => {}
            Some(LuauQueryDetails::CodeLenses { lenses }) => validate_code_lenses(lenses, source)?,
            Some(LuauQueryDetails::ExplainType { fact }) => {
                if let Some(value) = fact.as_mut() {
                    if value.selection.module != input.entry
                        || value.explicit_any_receiver.as_ref().is_some_and(|origin| {
                            origin.module != input.entry || origin.module_entry
                        })
                        || !valid_text(&value.ty)
                        || value
                            .expected_type
                            .as_ref()
                            .is_some_and(|ty| !valid_text(ty))
                        || value
                            .binding_type
                            .as_ref()
                            .is_some_and(|ty| !valid_text(ty))
                    {
                        return Err(transport("Invalid native type explanation"));
                    }
                    let mut selection = vec![value.selection.clone()];
                    remap_locations(&mut selection, &mut Vec::new(), input, stamp)?;
                    if let Some(location) = selection.pop() {
                        value.selection = location;
                        remap_locations(&mut value.locations, &mut Vec::new(), input, stamp)?;
                        if let Some(origin) = value.explicit_any_receiver.take() {
                            let mut location = vec![origin];
                            remap_locations(&mut location, &mut Vec::new(), input, stamp)?;
                            value.explicit_any_receiver = location.pop();
                        }
                    } else {
                        *fact = None;
                    }
                }
            }
            Some(LuauQueryDetails::ModuleExports {
                exports,
                type_exports,
                export_details,
                coverage,
            }) => {
                validate_module_exports(exports, type_exports, export_details, *coverage)?;
                for detail in export_details {
                    if let Some(location) = detail.location.take() {
                        let mut locations = vec![location];
                        remap_locations(&mut locations, &mut Vec::new(), input, stamp)?;
                        detail.location = locations.pop();
                    }
                }
            }
            Some(LuauQueryDetails::EmissionAnnotations {
                aliases,
                exports,
                return_span,
            }) => {
                let valid_label = |label: &LuauEmissionType| {
                    let mut bytes = label.name.bytes();
                    bytes
                        .next()
                        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
                        && label.name.len() <= 256
                        && bytes.all(|c| c.is_ascii_alphanumeric() || c == b'_')
                        && valid_text(&label.type_label)
                        && !label.type_label.contains(['\r', '\n', '\0'])
                };
                if aliases.len() > 128
                    || exports.len() > 128
                    || aliases.iter().any(|alias| {
                        !valid_label(&alias.label) || alias.span.to_source_span(source).is_none()
                    })
                    || exports.iter().any(|value| !valid_label(value))
                    || return_span.is_some_and(|span| span.to_source_span(source).is_none())
                    || !exports.is_empty() && return_span.is_none()
                {
                    return Err(transport("Invalid native LuaCATS emission metadata"));
                }
            }
            Some(LuauQueryDetails::ModelFacts {
                bindings,
                exports,
                type_exports,
                export_details,
                coverage,
                authored_bindings,
                symbols,
            }) => {
                validate_model_facts(
                    bindings,
                    exports,
                    type_exports,
                    export_details,
                    *coverage,
                    *authored_bindings,
                    symbols,
                    source,
                    !input
                        .source_overrides
                        .iter()
                        .any(|item| item.module == input.entry),
                )?;
                for detail in export_details {
                    if let Some(location) = detail.location.take() {
                        let mut locations = vec![location];
                        remap_locations(&mut locations, &mut Vec::new(), input, stamp)?;
                        detail.location = locations.pop();
                    }
                }
            }

            Some(LuauQueryDetails::CodeActions {
                actions,
                omission,
                missing_types,
                pool_wraps,
                missing_love_callbacks,
                local_annotations,
                asset_helper_rewrites,
                named_table_aliases,
                expression_refactors,
            }) => {
                validate_code_actions(actions, omission.as_deref(), source)?;
                validate_asset_helper_rewrites(asset_helper_rewrites, omission.as_deref(), source)?;
                validate_named_table_aliases(named_table_aliases, omission.as_deref(), source)?;
                validate_expression_refactors(expression_refactors, omission.as_deref(), source)?;
                validate_missing_types(missing_types, omission.as_deref(), source)?;
                for fact in missing_types {
                    validate_existing_type_imports(
                        &fact.existing,
                        |name| name == fact.name,
                        input,
                        stamp,
                        false,
                    )?;
                }
                pool_editor_details::validate_pool_wraps(pool_wraps, omission.as_deref(), source)?;
                validate_missing_love_callbacks(
                    missing_love_callbacks,
                    omission.as_deref(),
                    source,
                )?;
                validate_local_annotations(
                    local_annotations,
                    omission.as_deref(),
                    source,
                    editor_query_range(source, expected.options.as_ref())?,
                )?;
            }
            Some(LuauQueryDetails::TypeImports { contracts }) => {
                validate_type_import_contracts(
                    contracts,
                    &expected
                        .options
                        .as_ref()
                        .expect("validated type import options")
                        .import_candidates,
                    input,
                    stamp,
                )?;
            }
            Some(LuauQueryDetails::ValueImports { contracts, .. }) => {
                validate_value_import_contracts(
                    contracts,
                    &expected
                        .options
                        .as_ref()
                        .expect("validated value import options")
                        .import_candidates,
                    input,
                    stamp,
                )?
            }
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
            builtin_documentation: None,
            love_documentation: None,
            authored_parameter_tags: Vec::new(),
        };
        assert!(validate_signatures(std::slice::from_ref(&signature), Some(0), Some(0)).is_ok());
        assert!(validate_signatures(std::slice::from_ref(&signature), Some(1), Some(0)).is_err());
        assert!(validate_signatures(std::slice::from_ref(&signature), Some(0), Some(1)).is_err());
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
            role: super::super::LuauAnalysisSourceRole::LuaCatsInterface,
            module: dependency.clone(),
            authored_path: dependency.clone(),
            authored_version: snapshot.source_version(&dependency).unwrap(),
            analysis_source: Arc::from(generated),
            origins: Arc::new(vec![LuauProjectionOrigin {
                authored: origin_start..origin_start + "original".len(),
                generated: generated_start..generated_start + "projected".len(),
                documentation: None,
            }]),
            requires: Arc::default(),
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

        let edit = LuauEditorTextEdit {
            location: location(entry.clone(), 0, 6), // real "return" token bytes
            new_text: "result".into(),
        };
        assert!(validate_rename_edits(
            std::slice::from_ref(&edit),
            Some("return"),
            None,
            Some("result"),
            &input,
            &stamp
        )
        .is_ok());
        assert!(validate_rename_edits(
            &[edit.clone(), edit.clone()],
            Some("return"),
            None,
            Some("result"),
            &input,
            &stamp
        )
        .is_err());
        assert!(validate_rename_edits(
            std::slice::from_ref(&edit),
            Some("wrong"),
            None,
            Some("result"),
            &input,
            &stamp
        )
        .is_err());
        assert!(validate_rename_edits(
            &[edit],
            Some("return"),
            None,
            Some("other"),
            &input,
            &stamp
        )
        .is_err());
    }
}
