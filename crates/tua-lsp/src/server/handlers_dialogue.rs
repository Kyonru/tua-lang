//! Prose DSL navigation from the authored parser and actual retained
//! upstream registry interfaces, not an ordinary Luau cursor or legacy engine.
use super::*;
use tua_core::analysis::{luau_dialogue_contracts, luau_spike::LuauCancellation};

impl LspServer {
    pub(super) fn dialogue_project_response(
        &self,
        id: Value,
        message: &Value,
        tokens: &crate::server::scheduler::RequestCancellation,
    ) -> Value {
        let Some(uri) = message
            .pointer("/params/textDocument/uri")
            .and_then(Value::as_str)
        else {
            return error_response(id, -32602, "Select a Tua project".into());
        };
        let path = path_from_uri(uri);
        if let Some(library) = message.pointer("/params/characterLibrary") {
            use tua_core::analysis::luau_dialogue_contracts::LuauDialogueCastQuery;
            let version = self.document_versions.get(uri).copied();
            if version.is_none()
                || message.pointer("/params/documentVersion") != Some(&json!(version))
            {
                return error_response(
                    id,
                    -32602,
                    "Dialogue source changed; reopen the cast library".into(),
                );
            }
            let Some(cancellation) = tokens.luau.as_ref() else {
                return error_response(
                    id,
                    -32603,
                    "Could not allocate cast library cancellation".into(),
                );
            };
            let offset = library
                .get("offset")
                .and_then(Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .unwrap_or(0);
            let page = match self.analysis.dialogue_character_casts(
                &path,
                LuauDialogueCastQuery {
                    offset,
                    module: None,
                },
                cancellation,
            ) {
                Ok(page) => page,
                Err(error) => return adopted_error(id, error),
            };
            return response(
                id,
                json!({
                    "analysisRevision":self.analysis.revision(), "documentVersion":version,
                    "total":page.total, "scanned":page.scanned, "nextOffset":page.next_offset, "unavailable":page.unavailable,
                    "casts":page.casts.iter().map(|cast| json!({
                        "module":cast.module,"alias":cast.alias,"characterCount":cast.characters.len(),
                        "characters":cast.characters.iter().map(|(member,character)| json!({
                            "member":member,"name":character.name,"color":character.color
                        })).collect::<Vec<_>>()
                    })).collect::<Vec<_>>()
                }),
            );
        }
        let project = match self.analysis.dialogue_project(&path) {
            Ok(project) => project,
            Err(error) => return adopted_error(id, error),
        };
        let Some(workspace) = self.analysis.luau_workspace_for_path(&path) else {
            return error_response(id, -32602, "Select a Tua project".into());
        };
        if let Some(library) = message.pointer("/params/voiceLibrary") {
            let version = self.document_versions.get(uri).copied();
            if version.is_none()
                || message.pointer("/params/documentVersion") != Some(&json!(version))
            {
                return error_response(
                    id,
                    -32602,
                    "Dialogue source changed; reopen the voice library".into(),
                );
            }
            let prefix = library.get("prefix").and_then(Value::as_str).unwrap_or("");
            if prefix.len() > 256 {
                return error_response(id, -32602, "Voice search exceeds its length limit".into());
            }
            let mut authored =
                std::collections::BTreeMap::<String, std::collections::BTreeSet<String>>::new();
            for document in project.documents.values() {
                for line in document.sections.iter().flat_map(|section| &section.lines) {
                    let Some(voice) = &line.voice else { continue };
                    if let (Some(cue), Some(locale)) =
                        (voice["cue"].as_str(), voice["sourceLocale"].as_str())
                    {
                        if cue.starts_with(prefix) {
                            authored
                                .entry(cue.to_owned())
                                .or_default()
                                .insert(locale.to_owned());
                        }
                    }
                }
            }
            let authored_count = authored.len();
            let mut audio = std::collections::BTreeMap::<
                String,
                std::collections::BTreeSet<Option<String>>,
            >::new();
            let mut audio_error = None;
            if library["includeAudio"].as_bool() == Some(true) {
                if let Some(cancellation) = tokens.luau.as_ref() {
                    if let Err(error) = self.analysis.collect_luau_game_graphs(
                        tua_core::analysis::luau_spike::LuauEditorOperation::AudioGraph,
                        cancellation,
                        Some(workspace.root()),
                        |analysis| {
                            for system in analysis.audio_graph.systems {
                                for cue in system.cue_items {
                                    if cue.name.starts_with(prefix) {
                                        let asset = cue
                                            .source
                                            .filter(|source| source.kind == "asset")
                                            .and_then(|source| source.asset_path);
                                        audio.entry(cue.name).or_default().insert(asset);
                                    }
                                }
                            }
                        },
                    ) {
                        audio_error = Some(error.to_string());
                        audio.clear();
                    }
                }
            }
            let audio_count = audio.len();
            let i18n = &workspace.config().i18n;
            let locales = if i18n.enabled {
                i18n.catalogs
                    .iter()
                    .map(|catalog| catalog.locale.clone())
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            return response(
                id,
                json!({
                    "analysisRevision":self.analysis.revision(), "documentVersion":version,
                    "root":uri_from_path(workspace.root()), "locales":locales, "defaultLocale":i18n.default_locale,
                    "authored":authored.into_iter().take(512).map(|(cue, locales)| json!({"cue":cue,"sourceLocales":locales})).collect::<Vec<_>>(),
                    "audio":audio.into_iter().take(512).map(|(cue, assets)| json!({
                        "cue":cue,"asset":if assets.len() == 1 { assets.into_iter().next().flatten() } else { None }
                    })).collect::<Vec<_>>(),
                    "authoredTruncated":authored_count > 512, "audioTruncated":audio_count > 512, "audioError":audio_error
                }),
            );
        }
        // The contract inspector is queried on demand using actual native registry facts.
        if let Some(inspect) = message
            .pointer("/params/inspectUri")
            .and_then(Value::as_str)
        {
            let inspect = path_from_uri(inspect);
            if !project.documents.contains_key(&inspect) {
                return error_response(id, -32602, "Select a valid dialogue in the project".into());
            }
            let Some(cancellation) = tokens.luau.as_ref() else {
                return error_response(
                    id,
                    -32603,
                    "Could not allocate dialogue cancellation".into(),
                );
            };
            let facts = match self
                .analysis
                .luau_dialogue_facts(&inspect, None, cancellation)
            {
                Ok(facts) => facts,
                Err(error) => return adopted_error(id, error),
            };
            let imports = facts
                .imports
                .iter()
                .map(|(alias, path)| (alias, uri_from_path(path)))
                .collect::<std::collections::BTreeMap<_, _>>();
            return response(
                id,
                json!({"analysisRevision":self.analysis.revision(),"imports":imports,
                "characters":facts.characters,"contracts":facts.contracts}),
            );
        }
        let relative = |path: &Path| {
            path.strip_prefix(workspace.root())
                .unwrap_or(path)
                .to_string_lossy()
                .to_string()
        };
        let mut documents = Vec::new();
        let mut omitted = 0;
        let mut sections_remaining = 4096usize;
        let mut routes_remaining = 8192usize;
        for (path, document) in &project.documents {
            if documents.len() == 256 {
                omitted += 1;
                continue;
            }
            let Some(source) = self.analysis.luau_source_text(path) else {
                continue;
            };
            let preview = project.preview(path).expect("indexed document");
            let unreachable = document
                .reachability_diagnostics(path)
                .into_iter()
                .map(|warning| warning.line)
                .collect::<std::collections::BTreeSet<_>>();
            let sections = document.sections.iter().take(sections_remaining.min(512)).map(|section| json!({
                "label":section.label.value,
                "range":lsp_range_for_source(source, section.label.span),
                "entry":tua_core::dialogue_asset::project::DialogueProject::entries(document).any(|entry| entry.value == section.label.value),
                "unreachable":unreachable.contains(&section.label.span.start.line),
                "excerpt": section.lines.first().map(|line| line.text.value.chars().take(180).collect::<String>()),
                "kind":if section.wait.is_some() {"wait"} else if section.branch.is_some() {"branch"} else if section.action.is_some() {"action"} else {"dialogue"},
            })).collect::<Vec<_>>();
            let routes = preview
                .routes
                .iter()
                .take(routes_remaining.min(2048))
                .map(|route| {
                    use tua_core::dialogue_asset::preview::DialogueRouteKind;
                    let target = project.resolve(path, &route.target.value);
                    let kind = match route.kind {
                        DialogueRouteKind::Choice { .. } => "choice",
                        DialogueRouteKind::Fallback { .. } => "fallback",
                        DialogueRouteKind::Wait => "wait",
                        DialogueRouteKind::BranchTrue => "branchTrue",
                        DialogueRouteKind::BranchFalse => "branchFalse",
                        DialogueRouteKind::ActionSuccess => "actionSuccess",
                        DialogueRouteKind::ActionFailure => "actionFailure",
                    };
                    json!({"section":route.section, "target":route.target.value,
                    "targetUri":target.as_ref().ok().map(|(path, _)| uri_from_path(path)),
                    "targetLabel":target.as_ref().ok().map(|(_, label)| &label.value),
                    "kind":kind,
                    "range":lsp_range_for_source(source,route.target.span),
                    "error":target.err()})
                })
                .collect::<Vec<_>>();
            sections_remaining -= sections.len();
            routes_remaining -= routes.len();
            let imports = document
                .imports
                .iter()
                .chain(document.context.iter())
                .chain(document.actions.iter())
                .chain(document.events.iter())
                .map(|import| {
                    json!({
                        "alias":import.alias.value,"module":import.module.value,
                        "range":lsp_range_for_source(source,import.module.span)
                    })
                })
                .collect::<Vec<_>>();
            documents.push(json!({"uri":uri_from_path(path),"path":relative(path),
                "documentId":document.document_id.as_ref().map(|id| &id.value),"sections":sections,
                "sectionCount":document.sections.len(),"routes":routes,"routeCount":preview.routes.len(),"imports":imports}));
        }
        for (path, errors) in &project.invalid {
            if documents.len() == 256 {
                omitted += 1;
                continue;
            }
            documents.push(json!({"uri":uri_from_path(path),"path":relative(path),"error":errors.first().map(|error| &error.message),
                "sections":[],"routes":[],"imports":[]}));
        }
        response(
            id,
            json!({"analysisRevision":self.analysis.revision(),"root":uri_from_path(workspace.root()),
            "sourceRoot":uri_from_path(workspace.primary_source_root()),"documents":documents,"omitted":omitted}),
        )
    }

    /// Pure source proposal based on the current captured document version.
    pub(super) fn dialogue_graph_edit_response(
        &self,
        id: Value,
        message: &Value,
        tokens: &crate::server::scheduler::RequestCancellation,
    ) -> Value {
        let result = (|| -> Result<Value, String> {
            let document = self
                .document_request(message)
                .ok_or("Open a captured dialogue document")?;
            if document
                .path
                .extension()
                .is_none_or(|extension| extension != "tdialogue")
                || self
                    .analysis
                    .luau_workspace_for_path(&document.path)
                    .is_none()
            {
                return Err("Open a dialogue file in its Tua project".into());
            }
            let version = self.document_versions.get(document.uri).copied();
            if version.is_none() || document.params.get("documentVersion") != Some(&json!(version))
            {
                return Err("Dialogue source changed; refresh the graph and retry".into());
            }
            let edit: tua_core::dialogue_asset::graph_edit::GraphEdit = serde_json::from_value(
                document
                    .params
                    .get("edit")
                    .cloned()
                    .ok_or("Expected a graph edit")?,
            )
            .map_err(|error| error.to_string())?;
            let project = self
                .analysis
                .dialogue_project(&document.path)
                .map_err(|error| error.to_string())?;
            use tua_core::dialogue_asset::graph_edit::GraphEdit;
            if let GraphEdit::SetDocumentId { id } = &edit {
                if project.documents.iter().any(|(path, source)| {
                    path != &document.path
                        && source
                            .document_id
                            .as_ref()
                            .is_some_and(|existing| existing.value == *id)
                }) {
                    return Err(format!("Dialogue document ID '{id}' already exists"));
                }
            }
            if let GraphEdit::ImportCast { module, alias }
            | GraphEdit::SetCastModule {
                module: Some(module),
                alias,
            } = &edit
            {
                use tua_core::analysis::luau_dialogue_contracts::LuauDialogueCastQuery;
                let cancellation = tokens
                    .luau
                    .as_ref()
                    .ok_or("Could not allocate cast validation")?;
                let page = self
                    .analysis
                    .dialogue_character_casts(
                        &document.path,
                        LuauDialogueCastQuery {
                            offset: 0,
                            module: Some(module),
                        },
                        cancellation,
                    )
                    .map_err(|error| error.to_string())?;
                let cast = page
                    .casts
                    .first()
                    .ok_or("Choose a project module with compatible character exports")?;
                if let Some(existing) = &cast.alias {
                    if matches!(edit, GraphEdit::ImportCast { .. }) || existing != alias {
                        return Err(format!("This cast is already imported as {existing}"));
                    }
                }
            }
            let paste_sections = matches!(&edit, GraphEdit::PasteSections { .. });
            let checked_header = matches!(
                &edit,
                GraphEdit::SetContractModule { .. }
                    | GraphEdit::SetCastModule { .. }
                    | GraphEdit::SetBinding { .. }
                    | GraphEdit::SetLocalSpeaker { .. }
                    | GraphEdit::DisableRichText
                    | GraphEdit::PasteSections { .. }
                    | GraphEdit::PasteLines { .. }
            );
            let identity_edit = matches!(
                &edit,
                GraphEdit::AddSection { .. }
                    | GraphEdit::AddControlSection { .. }
                    | GraphEdit::AddLine { .. }
                    | GraphEdit::AddChoice { .. }
                    | GraphEdit::AddConnectedChoice { .. }
                    | GraphEdit::DuplicateSection { .. }
                    | GraphEdit::DuplicateLine { .. }
                    | GraphEdit::DuplicateChoice { .. }
                    | GraphEdit::PasteSections { .. }
                    | GraphEdit::PasteLines { .. }
                    | GraphEdit::RemoveSection { .. }
                    | GraphEdit::RemoveLine { .. }
                    | GraphEdit::RemoveRoute { .. }
                    | GraphEdit::EditChoice { .. }
                    | GraphEdit::EndSection { .. }
            );
            let checked_flow = match &edit {
                GraphEdit::AddControlSection { label, .. } => Some((label.clone(), None)),
                GraphEdit::EditControlSection { section, .. } => Some((section.clone(), None)),
                GraphEdit::EditChoice { section, id, .. } => {
                    Some((section.clone(), Some(id.clone())))
                }
                _ => None,
            };
            let checked_event = match &edit {
                GraphEdit::AddEvent { section, id, .. } => {
                    Some((section.clone(), id.clone(), None))
                }
                GraphEdit::EditEvent {
                    section, id, index, ..
                } => Some((section.clone(), id.clone(), Some(*index))),
                GraphEdit::DuplicateEvent { section, id, index } => {
                    Some((section.clone(), id.clone(), index.checked_add(1)))
                }
                _ => None,
            };
            let (speaker, presentation) = match &edit {
                GraphEdit::AddSection { speaker, .. } => (speaker.as_deref(), None),
                GraphEdit::AddLine {
                    speaker,
                    presentation,
                    ..
                }
                | GraphEdit::WriteLine {
                    speaker,
                    presentation,
                    ..
                } => (speaker.as_deref(), presentation.as_ref()),
                _ => (None, None),
            };
            let imported_speaker = speaker.filter(|value| {
                !project.documents.get(&document.path).is_some_and(|source| {
                    source
                        .speakers
                        .iter()
                        .any(|speaker| speaker.id.value == *value)
                })
            });
            if let Some((alias, name)) = imported_speaker.and_then(|value| value.split_once('.')) {
                let cancellation = tokens
                    .luau
                    .as_ref()
                    .ok_or("Could not allocate character validation")?;
                let facts = self
                    .analysis
                    .luau_dialogue_facts(&document.path, None, cancellation)
                    .map_err(|error| error.to_string())?;
                let character = facts
                    .characters
                    .get(alias)
                    .and_then(|members| members.get(name))
                    .ok_or("Choose a resolved character from the imported cast")?;
                if let Some(presentation) = presentation {
                    if let Some(expression) = &presentation.expression {
                        if !character.expressions.contains_key(expression) {
                            return Err(format!(
                                "Character {alias}.{name} has no checked expression '{expression}'"
                            ));
                        }
                    }
                    if presentation.speech.as_ref().and_then(Value::as_str) == Some("character")
                        && !character
                            .speech_profile
                            .as_ref()
                            .is_some_and(|profile| profile.compatible)
                    {
                        return Err(format!(
                            "Character {alias}.{name} needs a required typed speech profile"
                        ));
                    }
                }
            }
            let mut reserved = self
                .analysis
                .dialogue_text_ids(&document.path, document.source)
                .ok_or("Could not establish project text identities")?;
            let protected = if identity_edit {
                self.dialogue_production_keys(&document.path, document.params)?
            } else {
                Default::default()
            };
            reserved.extend(protected.iter().cloned());
            let proposed = tua_core::dialogue_asset::graph_edit::propose(
                &document.path,
                document.source,
                edit,
                &reserved,
            )?;
            let mut prior = project.unresolved_routes();
            let mut documents = project.documents.clone();
            let updated =
                tua_core::dialogue_asset::parse_dialogue_source(&document.path, &proposed.text)
                    .map_err(|_| "Invalid dialogue proposal")?;
            let workspace = self
                .analysis
                .luau_workspace_for_path(&document.path)
                .ok_or("Select a dialogue project")?;
            let mut review_baselines = Vec::new();
            if let Some(original) = project.documents.get(&document.path) {
                use tua_core::dialogue_asset::graph_edit::text_fields;
                let template = |text: &tua_core::dialogue_asset::DialogueText| {
                    text.rich
                        .as_ref()
                        .map_or_else(|| text.value.clone(), |rich| rich.source.clone())
                };
                let previous: std::collections::BTreeMap<_, _> = text_fields(original)
                    .map(|text| (text.id.value.as_str(), template(text)))
                    .collect();
                let changed: Vec<_> = text_fields(&updated)
                    .filter_map(|text| {
                        previous
                            .get(text.id.value.as_str())
                            .filter(|old| **old != template(text))
                            .map(|old| (&text.id.value, old))
                    })
                    .collect();
                if !changed.is_empty() {
                    if let Some(catalog) = self
                        .analysis
                        .adopted_i18n_catalog(workspace)
                        .map_err(|error| error.to_string())?
                    {
                        for (key, old) in changed {
                            let locales: Vec<_> = catalog
                                .locales()
                                .into_iter()
                                .filter(|locale| {
                                    !catalog.production_translation(key, locale)["exact"].is_null()
                                })
                                .collect();
                            if !locales.is_empty() {
                                let default = catalog.production_translation(
                                    key,
                                    &workspace.config().i18n.default_locale,
                                );
                                let baseline = default["exact"].as_str().unwrap_or(old);
                                review_baselines
                                    .push(json!({"key":key,"source":baseline,"locales":locales}));
                            }
                        }
                    }
                }
            }
            if !review_baselines.is_empty() {
                tua_core::path_security::reject_symlink_path(
                    workspace.root(),
                    &workspace.root().join("dialogue-localization.json"),
                )?;
            }
            if identity_edit && !protected.is_empty() {
                use tua_core::dialogue_asset::assists::text_ids;
                let remaining: std::collections::BTreeSet<_> = text_ids(&proposed.text).collect();
                if let Some(id) = text_ids(document.source)
                    .find(|id| protected.contains(*id) && !remaining.contains(*id))
                {
                    return Err(format!("Text '{id}' has localization or recording metadata. Remove its production references or refactor the identity before deleting it."));
                }
            }
            if checked_header {
                let cancellation = tokens
                    .luau
                    .as_ref()
                    .ok_or("Could not allocate header validation")?;
                let diagnostics = self
                    .analysis
                    .dialogue_proposal_diagnostics(&document.path, &proposed.text, cancellation)
                    .map_err(|error| error.to_string())?;
                let prior = self
                    .analysis
                    .luau_analysis(&document.path, &[], cancellation)
                    .map_err(|error| error.to_string())?;
                let mut prior = self.analysis.adopted_diagnostics_for_analysis(&prior);
                for error in diagnostics.into_iter().filter(|error| {
                    error.file == document.path
                        && error.severity == tua_core::DiagnosticSeverity::Error
                }) {
                    if let Some(index) = prior.iter().position(|previous| {
                        previous.file == error.file
                            && previous.severity == error.severity
                            && previous.message == error.message
                    }) {
                        prior.swap_remove(index);
                    } else {
                        return Err(error.message);
                    }
                }
            }
            if checked_flow.is_some() || checked_event.is_some() {
                let cancellation = tokens
                    .luau
                    .as_ref()
                    .ok_or("Could not allocate flow validation")?;
                let diagnostics = self
                    .analysis
                    .dialogue_proposal_diagnostics(&document.path, &proposed.text, cancellation)
                    .map_err(|error| error.to_string())?;
                let (start, end) = if let Some((label, id, index)) = checked_event {
                    let line = updated
                        .sections
                        .iter()
                        .find(|section| section.label.value == label)
                        .and_then(|section| {
                            section.lines.iter().find(|line| line.text.id.value == id)
                        })
                        .ok_or("Notification owner no longer exists")?;
                    let event = match index {
                        Some(index) => line.events.get(index),
                        None => line.events.last(),
                    }
                    .ok_or("Notification no longer exists")?;
                    (event.span.start.line, event.span.end.line)
                } else {
                    let (label, choice_id) = checked_flow.ok_or("Flow section no longer exists")?;
                    let changed = updated
                        .sections
                        .iter()
                        .find(|section| section.label.value == label)
                        .ok_or("Flow section no longer exists")?;
                    if let Some(id) = choice_id {
                        let choice = changed
                            .lines
                            .iter()
                            .flat_map(|line| &line.choices)
                            .find(|choice| choice.text.id.value == id)
                            .ok_or("Choice no longer exists")?;
                        let start = choice.text.span.start.line;
                        let end = [
                            choice.visible_expression_span.map(|span| span.end.line),
                            choice.enabled_expression_span.map(|span| span.end.line),
                            choice.reason.as_ref().map(|reason| reason.span.end.line),
                        ]
                        .into_iter()
                        .flatten()
                        .max()
                        .unwrap_or(start);
                        (start, end)
                    } else {
                        let start = changed.label.span.start.line;
                        let end = changed
                            .wait
                            .as_ref()
                            .map(|wait| wait.span.end.line)
                            .or_else(|| {
                                changed
                                    .branch
                                    .as_ref()
                                    .map(|branch| branch.no.span.end.line)
                            })
                            .or_else(|| changed.action.as_ref().map(|action| action.span.end.line))
                            .unwrap_or(start);
                        (start, end)
                    }
                };
                if let Some(error) = diagnostics.iter().find(|error| {
                    error.file == document.path
                        && error.severity == tua_core::DiagnosticSeverity::Error
                        && error.line >= start
                        && error.line <= end
                }) {
                    return Err(error.message.clone());
                }
                // Catch errors whose checker spans point to the containing document.
                if diagnostics.iter().any(|error| {
                    error.file == document.path
                        && error.severity == tua_core::DiagnosticSeverity::Error
                }) {
                    let prior = self
                        .analysis
                        .luau_analysis(&document.path, &[], cancellation)
                        .map_err(|error| error.to_string())?;
                    let prior = self.analysis.adopted_diagnostics_for_analysis(&prior);
                    if let Some(error) = diagnostics.into_iter().find(|error| {
                        error.file == document.path
                            && error.severity == tua_core::DiagnosticSeverity::Error
                            && !prior.iter().any(|previous| {
                                previous.file == error.file && previous.message == error.message
                            })
                    }) {
                        return Err(error.message);
                    }
                }
            }
            let layout_changes = documents
                .get(&document.path)
                .into_iter()
                .flat_map(|old| old.sections.iter())
                .filter_map(|old| {
                    let next = updated
                        .sections
                        .iter()
                        .find(|section| section.label.value == old.label.value)?;
                    let (before, after) = (old.layout_key(), next.layout_key());
                    (before != after).then(|| json!({"before":before,"after":after}))
                })
                .collect::<Vec<_>>();
            let pasted_sections = if paste_sections {
                let prior = documents
                    .get(&document.path)
                    .ok_or("Dialogue source no longer exists")?;
                updated.sections.iter().filter(|section| !prior.sections.iter().any(|old| old.label.value == section.label.value))
                    .map(|section| json!({"label": section.label.value, "layoutKey": section.layout_key()})).collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            documents.insert(document.path.clone(), std::sync::Arc::new(updated));
            let next = tua_core::dialogue_asset::project::DialogueProject::new(
                documents,
                project.invalid.clone(),
            );
            if let Some((_, error)) =
                next.unresolved_routes()
                    .into_iter()
                    .find(|(target, error)| {
                        if let Some(index) = prior.iter().position(|(old_target, old)| {
                            old.file == error.file && old_target == target
                        }) {
                            prior.swap_remove(index);
                            false
                        } else {
                            true
                        }
                    })
            {
                return Err(format!(
                    "{}; use project navigation or Rename Symbol to update incoming routes",
                    error.message
                ));
            }
            let edits = proposed
                .edits
                .into_iter()
                .map(|edit| crate::server::protocol::lsp_text_edit(edit, document.source))
                .collect::<Vec<_>>();
            Ok(
                json!({"documentVersion": version, "proposedText": proposed.text, "edits": edits, "layoutChanges": layout_changes, "pastedSections": pasted_sections,"reviewBaselines":review_baselines,"productionRoot":uri_from_path(workspace.root())}),
            )
        })();
        match result {
            Ok(value) => response(id, value),
            Err(message) => error_response(id, -32602, message),
        }
    }

    fn dialogue_production_keys(
        &self,
        path: &Path,
        params: &Value,
    ) -> Result<std::collections::BTreeSet<String>, String> {
        let workspace = self
            .analysis
            .luau_workspace_for_path(path)
            .ok_or("Select a dialogue project")?;
        let mut keys = std::collections::BTreeSet::new();
        if let Some(catalog) = self
            .analysis
            .adopted_i18n_catalog(workspace)
            .map_err(|error| error.to_string())?
        {
            keys.extend(catalog.catalog_keys().map(str::to_owned));
        }
        let metadata_path = workspace.root().join("dialogue-localization.json");
        tua_core::path_security::reject_symlink_path(workspace.root(), &metadata_path)?;
        let source = if let Some(snapshot) = params.get("dialogueMetadata") {
            if snapshot.get("uri").and_then(Value::as_str)
                != Some(uri_from_path(&metadata_path).as_str())
            {
                return Err("Localization metadata belongs to another project".into());
            }
            snapshot
                .get("source")
                .and_then(Value::as_str)
                .filter(|source| source.len() <= tua_core::input_limits::MAX_SOURCE_BYTES)
                .ok_or("Invalid localization metadata snapshot")?
                .to_owned()
        } else if let Some(source) = self.analysis.luau_source_text(&metadata_path) {
            source.to_owned()
        } else {
            match tua_core::input_limits::read_source(&metadata_path) {
                Ok(source) => source,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(keys),
                Err(error) => return Err(error.to_string()),
            }
        };
        let metadata: Value = serde_json::from_str(&source)
            .map_err(|error| format!("Invalid localization metadata: {error}"))?;
        if metadata["schemaVersion"].as_u64() != Some(1) {
            return Err("Invalid localization metadata schema".into());
        }
        for name in ["associations", "reviewed"] {
            if name == "reviewed" && metadata.get(name).is_none() {
                continue;
            }
            let records = metadata[name]
                .as_object()
                .ok_or("Invalid localization metadata records")?;
            keys.extend(records.keys().cloned());
        }
        Ok(keys)
    }

    /// Format an unsaved visual writing draft without changing the document overlay.
    pub(super) fn dialogue_format_draft_response(&self, id: Value, message: &Value) -> Value {
        let result = (|| -> Result<Value, String> {
            let document = self
                .document_request(message)
                .ok_or("Open a captured dialogue document")?;
            if document
                .path
                .extension()
                .is_none_or(|extension| extension != "tdialogue")
                || self
                    .analysis
                    .luau_workspace_for_path(&document.path)
                    .is_none()
            {
                return Err("Open a dialogue file in its Tua project".into());
            }
            let version = self.document_versions.get(document.uri).copied();
            if version.is_none() || document.params.get("documentVersion") != Some(&json!(version))
            {
                return Err("Dialogue source changed; refresh the preview and retry".into());
            }
            let text = document.params["text"]
                .as_str()
                .ok_or("Expected dialogue draft text")?;
            let selection = |name| {
                document.params[name]
                    .as_u64()
                    .and_then(|value| usize::try_from(value).ok())
            };
            let start = selection("start").ok_or("Expected a selection start")?;
            let end = selection("end").ok_or("Expected a selection end")?;
            use tua_core::dialogue_asset::rich_text::FieldKind;
            let kind = match document.params.get("field").and_then(Value::as_str) {
                None | Some("line") => FieldKind::Line,
                Some("choice") => FieldKind::Choice,
                Some("reason") => FieldKind::Reason,
                _ => return Err("Expected a line, choice or reason draft".into()),
            };
            if document.params["preview"].as_bool() == Some(true) {
                let runs = tua_core::dialogue_asset::preview::draft_rich_runs(text, kind)?;
                let active =
                    tua_core::dialogue_asset::editor::draft_active_formats(text, start, end, kind);
                return Ok(json!({"documentVersion":version,"runs":runs,"activeFormats":active}));
            }
            let format = document.params["format"]
                .as_str()
                .ok_or("Expected a formatting action")?;
            let formatted = tua_core::dialogue_asset::editor::format_draft_with_value(
                document.source,
                text,
                start,
                end,
                format,
                document.params.get("value").and_then(Value::as_str),
                kind,
            )?;
            Ok(
                json!({"documentVersion":version,"start":formatted.start,"end":formatted.end,"text":formatted.text}),
            )
        })();
        match result {
            Ok(value) => response(id, value),
            Err(message) => error_response(id, -32602, message),
        }
    }

    pub(super) fn adopted_dialogue_structure(
        &self,
        id: Value,
        document: &DocumentRequest<'_>,
        request: RequestKind,
        positions: &[SourcePosition],
    ) -> Value {
        let result = match request {
            RequestKind::SelectionRange => {
                let ranges = tua_core::selection_range::selection_ranges_dialogue_source(
                    document.source,
                    positions,
                );
                json!(ranges
                    .into_iter()
                    .flatten()
                    .map(|range| { lsp_selection_range_from_core(range, document.source) })
                    .collect::<Vec<_>>())
            }
            RequestKind::SemanticTokensFull | RequestKind::SemanticTokensDelta => {
                let result_id = self.store_semantic_token_result(document.uri, &[]);
                lsp_semantic_tokens(Vec::new(), Some(&result_id))
            }
            RequestKind::SemanticTokensRange => lsp_semantic_tokens(Vec::new(), None),
            // Dialogue highlighting is provided by its own grammar. General
            // Luau symbol/fold/lens queries have no authored targets here.
            _ => json!([]),
        };
        response(id, result)
    }

    pub(super) fn adopted_dialogue_response(
        &self,
        id: Value,
        document: &DocumentRequest<'_>,
        request: RequestKind,
        position: SourcePosition,
        cancellation: &LuauCancellation,
    ) -> Value {
        // Directive names and fixed syntax arguments only need the authored
        // source; there is no imported type query to resolve.
        let directives = &document.source;
        match request {
            RequestKind::Completion => {
                if let Some(items) = tua_core::dialogue_asset::directives::completions(
                    &document.path,
                    directives,
                    position,
                ) {
                    return self.adopted_resolved_completions(id, document, position, items);
                }
            }
            RequestKind::Hover => {
                if let Some(hover) =
                    tua_core::dialogue_asset::directives::hover(directives, position)
                {
                    return response(id, lsp_hover_from_core(hover, document.source));
                }
            }
            _ => {}
        }
        // Authored text IDs are catalog identities, separate from flow
        // labels. The existing source-backed I18n domain owns these edits.
        if document
            .source
            .lines()
            .nth(position.line.saturating_sub(1))
            .is_some_and(|line| line.trim_start().starts_with("// @id "))
        {
            match self
                .analysis
                .luau_analysis(&document.path, &[], cancellation)
            {
                Ok(analysis) => {
                    if let Some(value) = self.adopted_i18n_response(
                        &id,
                        document,
                        request,
                        position,
                        &analysis,
                        cancellation,
                    ) {
                        return value;
                    }
                }
                // An unfinished authored DSL has no checked data module. Its
                // non-localization source tokens may still be navigable.
                Err(tua_core::analysis::luau_spike::LuauError::DomainRejected(_)) => {}
                Err(error) => return adopted_error(id, error),
            }
        }
        let flow_token = tua_core::dialogue_asset::flow::name_at(document.source, position);
        let document_id = document
            .source
            .lines()
            .nth(position.line.saturating_sub(1))
            .is_some_and(|line| line.trim_start().starts_with("@document "));
        let project = if flow_token.is_some() || document_id {
            self.analysis.dialogue_project(&document.path).ok()
        } else {
            None
        };
        if let Some(project) = &project {
            if let Some(symbol) = project.symbol_at(&document.path, document.source, position) {
                let location = |path: &Path, name: &tua_core::dialogue_asset::DialogueName| {
                    Some(
                        json!({"uri":uri_from_path(path),"range":lsp_range_for_source(self.analysis.luau_source_text(path)?,name.span)}),
                    )
                };
                match request {
                    RequestKind::Definition | RequestKind::TypeDefinition => {
                        return response(
                            id,
                            location(&symbol.path, &symbol.definition).unwrap_or(Value::Null),
                        );
                    }
                    RequestKind::PrepareRename => {
                        let prepared = if project.invalid.is_empty() {
                            json!({"range":lsp_range_for_source(document.source,symbol.token.span),"placeholder":symbol.token.value})
                        } else {
                            Value::Null
                        };
                        return response(id, prepared);
                    }
                    RequestKind::Rename => {
                        let Some(name) = document.params.get("newName").and_then(Value::as_str)
                        else {
                            return error_response(
                                id,
                                -32602,
                                "Expected dialogue rename replacement".into(),
                            );
                        };
                        let Some(edits) = project.rename(&symbol, name) else {
                            return response(id, Value::Null);
                        };
                        let mut changes = serde_json::Map::new();
                        for edit in edits {
                            let Some(source) = self.analysis.luau_source_text(&edit.path) else {
                                return response(id, Value::Null);
                            };
                            changes
                                .entry(uri_from_path(&edit.path))
                                .or_insert_with(|| json!([]))
                                .as_array_mut()
                                .expect("rename edit list")
                                .push(crate::server::protocol::lsp_text_edit(edit, source));
                        }
                        return response(id, json!({"changes":changes}));
                    }
                    RequestKind::References | RequestKind::DocumentHighlight => {
                        let highlights = request == RequestKind::DocumentHighlight;
                        let include = highlights
                            || document
                                .params
                                .pointer("/context/includeDeclaration")
                                .and_then(Value::as_bool)
                                .unwrap_or(false);
                        let references = project
                            .references(&symbol)
                            .into_iter()
                            .filter(|(_, _, declaration)| include || !declaration);
                        let result = if highlights {
                            references.filter(|(path,_,_)| path == &document.path)
                                .map(|(_,name,_)| json!({"range":lsp_range_for_source(document.source,name.span)})).collect::<Vec<_>>()
                        } else {
                            references
                                .filter_map(|(path, name, _)| location(&path, &name))
                                .collect::<Vec<_>>()
                        };
                        return response(id, json!(result));
                    }
                    RequestKind::Hover if symbol.path != document.path || document_id => {
                        return response(
                            id,
                            json!({"contents": {"kind":"plaintext","value": format!("Dialogue {} — {}:{}",symbol.definition.value,symbol.path.file_name().unwrap_or_default().to_string_lossy(),symbol.definition.span.start.line)},
                            "range":lsp_range_for_source(document.source,symbol.token.span)}),
                        );
                    }
                    _ => {}
                }
            } else if flow_token
                .as_ref()
                .is_some_and(|token| token.value.contains('#'))
                && matches!(
                    request,
                    RequestKind::PrepareRename
                        | RequestKind::Rename
                        | RequestKind::Definition
                        | RequestKind::TypeDefinition
                )
            {
                return response(id, Value::Null);
            }
        }
        let facts =
            match self
                .analysis
                .luau_dialogue_facts(&document.path, Some(position), cancellation)
            {
                Ok(facts) => facts,
                Err(error) => return adopted_error(id, error),
            };
        let location = |path: &Path, span: SourceSpan| {
            let source = self.analysis.luau_source_text(path)?;
            Some(json!({"uri": uri_from_path(path), "range": lsp_range_for_source(source, span)}))
        };
        match request {
            RequestKind::Completion => {
                let mut items = facts.completions(&document.path, document.source, position);
                if let Some(project) = project {
                    items.extend(
                        project
                            .target_completions(&document.path, document.source, position)
                            .into_iter()
                            .map(|label| tua_core::Completion {
                                label,
                                kind: tua_core::CompletionKind::Value,
                                detail: Some("dialogue project entry".into()),
                                documentation: None,
                                deprecation: None,
                                insert_text: None,
                                filter_text: None,
                                is_snippet: false,
                                module_path: None,
                                source_module: None,
                                additional_text_edits: Vec::new(),
                            }),
                    );
                }
                self.adopted_resolved_completions(id, document, position, items)
            }
            RequestKind::Hover => response(
                id,
                facts
                    .hover(&document.path, document.source, position)
                    .map(|value| lsp_hover_from_core(value, document.source))
                    .unwrap_or(Value::Null),
            ),
            RequestKind::Definition | RequestKind::TypeDefinition => response(
                id,
                facts
                    .definition(&document.path, document.source, position, |path| {
                        self.analysis.luau_source_text(path)
                    })
                    .and_then(|value| location(&value.path, value.span))
                    .unwrap_or(Value::Null),
            ),
            RequestKind::PrepareRename => response(
                id,
                luau_dialogue_contracts::flow_rename_target(
                    &document.path,
                    document.source,
                    position,
                )
                .map(|target| lsp_prepare_rename_from_core(target, document.source))
                .unwrap_or(Value::Null),
            ),
            RequestKind::Rename => {
                let Some(name) = document.params.get("newName").and_then(Value::as_str) else {
                    return error_response(
                        id,
                        -32602,
                        "Expected dialogue rename replacement".into(),
                    );
                };
                let edit = luau_dialogue_contracts::rename_flow(
                    &document.path,
                    document.source,
                    position,
                    name,
                );
                let Some(edit) = edit else {
                    return response(id, Value::Null);
                };
                let mut changes = serde_json::Map::new();
                for item in edit.edits {
                    let uri = uri_from_path(&item.path);
                    let Some(source) = self.analysis.luau_source_text(&item.path) else {
                        return error_response(
                            id,
                            -32603,
                            "Missing current dialogue rename source".into(),
                        );
                    };
                    changes
                        .entry(uri)
                        .or_insert_with(|| json!([]))
                        .as_array_mut()
                        .expect("rename edit list")
                        .push(crate::server::protocol::lsp_text_edit(item, source));
                }
                response(id, json!({"changes": changes}))
            }
            RequestKind::References | RequestKind::DocumentHighlight => {
                let include = request == RequestKind::DocumentHighlight
                    || document
                        .params
                        .pointer("/context/includeDeclaration")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                let references = facts
                    .references(&document.path, document.source, position, include)
                    .unwrap_or_default();
                if request == RequestKind::DocumentHighlight {
                    response(id, json!(references.into_iter().filter(|reference| reference.path == document.path)
                        .map(|reference| json!({"range": lsp_range_for_source(document.source, reference.span)})).collect::<Vec<_>>()))
                } else {
                    response(
                        id,
                        json!(references
                            .into_iter()
                            .filter_map(|reference| location(&reference.path, reference.span))
                            .collect::<Vec<_>>()),
                    )
                }
            }
            RequestKind::Implementation => response(id, json!([])),
            _ => response(id, Value::Null),
        }
    }

    pub(super) fn adopted_dialogue_colors(
        &self,
        message: &Value,
        tokens: &crate::server::scheduler::RequestCancellation,
        edit: bool,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(request) = self.document_request(message) else {
            return response(id, Value::Null);
        };
        let Some(cancellation) = tokens.luau.as_ref() else {
            return response(id, Value::Null);
        };
        let version = self.document_versions.get(request.uri).copied();
        if edit
            && (version.is_none() || request.params.get("documentVersion") != Some(&json!(version)))
        {
            return error_response(
                id,
                -32602,
                "Dialogue source changed; refresh its preview".into(),
            );
        }
        let facts = match self
            .analysis
            .luau_dialogue_facts(&request.path, None, cancellation)
        {
            Ok(facts) => facts,
            Err(error) => return adopted_error(id, error),
        };
        if edit {
            let speaker = request
                .params
                .get("speaker")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let color = request
                .params
                .get("color")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let Some(change) =
                facts.color_edit(speaker, color, |path| self.analysis.luau_source_text(path))
            else {
                return error_response(
                    id,
                    -32602,
                    "Choose a valid color for a source-owned character literal".into(),
                );
            };
            let Some(source) = self.analysis.luau_source_text(&change.path) else {
                return response(id, Value::Null);
            };
            return response(
                id,
                json!({
                    "documentVersion": version,
                    "uri": uri_from_path(&change.path),
                    "source": source,
                    "edit": crate::server::protocol::lsp_text_edit(change, source)
                }),
            );
        }
        let colors = facts.preview(&request.path, request.source).map(|preview| {
            preview.characters.iter().filter_map(|(&(section, line), character)| {
                let color = character.color.as_ref()?;
                let speaker = preview.document.sections.get(section)?.lines.get(line)?.speaker.as_ref()?;
                Some(json!({"range": lsp_range_for_source(request.source, speaker.span), "color": color}))
            }).collect::<Vec<_>>()
        }).unwrap_or_default();
        response(id, json!({"documentVersion": version, "colors": colors}))
    }

    pub(super) fn adopted_dialogue_playtest(
        &self,
        message: &Value,
        tokens: &crate::server::scheduler::RequestCancellation,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(request) = self.document_request(message) else {
            return error_response(id, -32602, "Open a captured dialogue document".into());
        };
        if request
            .path
            .extension()
            .is_none_or(|extension| extension != "tdialogue")
        {
            return error_response(id, -32602, "Select a .tdialogue file".into());
        }
        let version = self.document_versions.get(request.uri).copied();
        if version.is_none() || request.params.get("documentVersion") != Some(&json!(version)) {
            return error_response(id, -32602, "Dialogue changed; restart the playtest".into());
        }
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(
                id,
                -32603,
                "Could not allocate playtest cancellation".into(),
            );
        };
        let plan = match self
            .analysis
            .dialogue_playtest_plan(&request.path, cancellation)
        {
            Ok(plan) => plan,
            Err(error) => return adopted_error(id, error),
        };
        let revision = plan.input_revision;
        if request
            .params
            .get("analysisRevision")
            .is_some_and(|expected| expected != &json!(revision))
        {
            return error_response(
                id,
                -32602,
                "Project source changed; restart the playtest".into(),
            );
        }
        if request.params.get("describe").and_then(Value::as_bool) == Some(true) {
            return response(
                id,
                json!({"documentVersion":version,"analysisRevision":revision,"description":plan.description}),
            );
        }
        let input = match serde_json::from_value::<tua_core::dialogue_asset::playtest::PlaytestInput>(
            request.params.get("input").cloned().unwrap_or(Value::Null),
        ) {
            Ok(input) => input,
            Err(error) => return error_response(id, -32602, error.to_string()),
        };
        let result = match plan.run(input, cancellation) {
            Ok(result) => result,
            Err(error) => return adopted_error(id, error),
        };
        let location = |location: &tua_core::dialogue_asset::playtest::PlaytestLocation| {
            Some(json!({"uri":uri_from_path(&location.path),
                "range":lsp_range_for_source(self.analysis.luau_source_text(&location.path)?,location.span)}))
        };
        let transcript = result
            .transcript
            .iter()
            .filter_map(|(id, source)| Some((id, location(source)?)))
            .collect::<std::collections::BTreeMap<_, _>>();
        response(
            id,
            json!({"documentVersion":version,"analysisRevision":revision,"description":plan.description,
            "playtest":result.value,"activeSource":result.active.as_ref().and_then(location),"transcriptSources":transcript}),
        )
    }

    pub(super) fn adopted_dialogue_preview(
        &self,
        message: &Value,
        tokens: &crate::server::scheduler::RequestCancellation,
    ) -> Value {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(request) = self.document_request(message) else {
            return response(
                id,
                json!({"analysisRevision": null, "documentVersion": null, "preview": null}),
            );
        };
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(
                id,
                -32603,
                "Could not allocate dialogue preview cancellation".into(),
            );
        };
        let facts = match self
            .analysis
            .luau_dialogue_facts(&request.path, None, cancellation)
        {
            Ok(facts) => facts,
            Err(error) => return adopted_error(id, error),
        };
        let mock = request.params.get("mockContext").map(|value| {
            value
                .as_str()
                .ok_or_else(|| "mockContext must be JSON text".to_owned())
                .and_then(tua_core::dialogue_asset::mock::DialogueMockContext::parse)
        });
        let mock_error = mock.as_ref().and_then(|result| result.as_ref().err());
        let mock_context = mock.as_ref().and_then(|result| result.as_ref().ok());
        let project = self.analysis.dialogue_project(&request.path).ok();
        let diagnostics = self
            .analysis
            .luau_diagnostics(&request.path, cancellation)
            .map(|diagnostics| {
                diagnostics
                    .into_iter()
                    .filter(|diagnostic| diagnostic.file == request.path)
                    .take(100)
                    .map(|diagnostic| {
                        crate::server::protocol::lsp_diagnostic_from_core(
                            diagnostic,
                            request.source,
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let issues = project
            .as_ref()
            .and_then(|project| project.invalid.get(&request.path))
            .map(|errors| {
                errors
                    .iter()
                    .take(100)
                    .cloned()
                    .map(|error| {
                        crate::server::protocol::lsp_diagnostic_from_core(error, request.source)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        response(
            id,
            json!({
                "analysisRevision": self.analysis.revision(),
                "documentVersion": self.document_versions.get(request.uri).copied(),
                "initialView": self.analysis.luau_workspace_for_path(&request.path)
                    .map_or("flow", |workspace| workspace.config().dialogue.preview_view.as_str()),
                "mockError": mock_error,
                "issues": issues,
                "preview": facts.preview(&request.path, request.source).map(|preview| {
                    let evaluated = mock_context.map(|facts| preview.evaluate_conditions(facts));
                    let text = mock_context.map(|facts| preview.format_texts(facts));
                    let external = project.as_ref().map(|project| preview.routes.iter().enumerate()
                        .filter(|(_,route)| route.target.value.contains('#'))
                        .filter_map(|(index,route)| match project.resolve(&request.path,&route.target.value) {
                            Ok((path,label)) => Some((index,json!({"uri":uri_from_path(path),"label":label.value,"range":lsp_range_for_source(self.analysis.luau_source_text(path)?,label.span)}))),
                            Err(message) => Some((index,json!({"error":message}))),
                        }).collect::<Vec<_>>()).unwrap_or_default();
                    let entries = project.as_ref().map(|project| project.compatible_entries(&preview.document)).unwrap_or_default();
                    let localized = self.analysis.luau_workspace_for_path(&request.path)
                        .and_then(|workspace| self.analysis.adopted_i18n_catalog(workspace).ok().flatten())
                        .map(|catalog| catalog.dialogue_reader_locale(&preview.document, request.params.get("locale").and_then(Value::as_str), mock_context));
                    let mut speakers = preview.document.speakers.iter().map(|speaker| {
                        json!({"id":speaker.id.value,"name":speaker.name,"local":true})
                    }).collect::<Vec<_>>();
                    for (alias, members) in &facts.characters {
                        for (name, character) in members {
                            speakers.push(json!({
                                "id":format!("{alias}.{name}"),"alias":alias,"name":character.name,
                                "color":character.color,"font":character.font,"portrait":character.portrait,
                                "speechProfile":character.speech_profile,
                                "expressions":character.expressions.iter().map(|(name, expression)|
                                    json!({"name":name,"portrait":expression.portrait,"animation":expression.animation})
                                ).collect::<Vec<_>>()
                            }));
                        }
                    }
                    let typography = self.analysis.luau_workspace_for_path(&request.path).map(|workspace| {
                        use tua_core::dialogue_asset::typography;
                        let config = &workspace.config().dialogue;
                        let key = typography::document_key(&preview.document, &request.path, workspace.root());
                        let base = typography::font_for(config, &preview.document, &key, None, None);
                        for speaker in &mut speakers {
                            if let Some(id) = speaker["id"].as_str() {
                                let character_key = typography::character_key(&preview.document, &key, id);
                                speaker["fontKey"] = json!(character_key);
                            }
                        }
                        let lines = preview.document.sections.iter().take(200).enumerate().map(|(section_index, section)| section.lines.iter().take(100).enumerate().map(|(line_index, line)|
                            typography::font_for(config, &preview.document, &key, line.speaker.as_ref(), preview.characters.get(&(section_index, line_index)).and_then(|character| character.font.as_deref()))
                        ).collect::<Vec<_>>()).collect::<Vec<_>>();
                        json!({"documentKey": key, "base": base, "styleFonts": config.style_fonts, "lines": lines})
                    });
                    let unreachable = preview.document.reachability_diagnostics(&request.path).into_iter()
                        .map(|warning| (warning.line, crate::server::protocol::lsp_diagnostic_from_core(warning, request.source)))
                        .collect::<std::collections::BTreeMap<_,_>>();
                    let linked = project.as_ref().map(|project| project.qualified_entry_references(&request.path)).unwrap_or_default();
                    let has_context = preview.document.context.is_some();
                    let has_actions = preview.document.actions.is_some() && preview.document.document_id.is_some();
                    let has_events = preview.document.events.is_some() && preview.document.document_id.is_some();
                    let preview_imports = preview.document.imports.iter().map(|import| json!({"alias":import.alias.value,"module":import.module.value})).collect::<Vec<_>>();
                    let default_mock = tua_core::dialogue_asset::mock::default_mock(&preview.document, &facts.contracts.context_fields, false);
                    let mut output = crate::server::protocol::lsp_dialogue_preview_from_core(preview, request.source);
                    output["defaultMock"] = json!(default_mock);
                    if let Some(typography) = typography {
                        output["typography"] = typography;
                    }
                    if let Some(sections) = output["sections"].as_array_mut() {
                        for section in sections {
                            let line = section["range"]["start"]["line"].as_u64().unwrap_or(0) as usize + 1;
                            section["unreachable"] = json!(unreachable.contains_key(&line));
                            section["linked"] = json!(section["label"].as_str().is_some_and(|label| linked.contains(label)));
                        }
                    }
                    output["flowIssues"] = json!(unreachable.into_values().collect::<Vec<_>>());
                    output["diagnostics"] = json!(diagnostics);
                    output["authoringCasts"] = json!(preview_imports);
                    output["authoringSpeakers"] = json!(speakers);
                    let registry = |payloads: &std::collections::BTreeMap<String, luau_dialogue_contracts::LuauDialoguePayload>| payloads.iter().map(|(name, payload)| {
                        let location = payload.origin.as_ref().and_then(|origin| {
                            let source = self.analysis.luau_source_text(&origin.module)?;
                            Some(json!({"uri":uri_from_path(&origin.module),"range":lsp_range_for_source(source, origin.span.to_source_span(source)?)}))
                        });
                        json!({"name":name,"type":payload.type_label,"fields":payload.fields.iter().map(|field| json!({"path":field.path,"type":field.type_label,"optional":field.optional,"scalar":field.scalar})).collect::<Vec<_>>(),"location":location})
                    }).collect::<Vec<_>>();
                    output["authoringContracts"] = json!({
                        "hasContext": has_context,
                        "hasActions": has_actions,
                        "hasEvents": has_events,
                        "contextFields": facts.contracts.context_fields.iter().filter(|field| field.scalar).map(|field| json!({"path":field.path,"type":field.type_label,"optional":field.optional})).collect::<Vec<_>>(),
                        "actions": registry(&facts.contracts.actions),
                        "events": registry(&facts.contracts.events)
                    });
                    if let Some(workspace) = self.analysis.luau_workspace_for_path(&request.path) {
                        let defaults = &workspace.config().dialogue;
                        output["authoringSettings"]["defaults"] = json!({"context":defaults.context,"actions":defaults.actions,"events":defaults.events,"characters":defaults.characters,"characterAlias":defaults.character_alias,"richText":defaults.rich_text});
                    }
                    output["localization"] = json!(localized);
                    output["projectEntries"] = json!(entries);
                    if let Some(routes) = output["routes"].as_array_mut() {
                        for (index,location) in external { routes[index]["external"] = location; }
                    }
                    output["mock"] = evaluated.map(|mock| {
                        let mut result = crate::server::protocol::lsp_dialogue_mock_from_core(mock, request.source);
                        result["text"] = text.map(|text| crate::server::protocol::lsp_dialogue_mock_text_from_core(text, request.source)).unwrap_or(Value::Null);
                        result
                    }).unwrap_or(Value::Null);
                    output
                })
            }),
        )
    }
}
