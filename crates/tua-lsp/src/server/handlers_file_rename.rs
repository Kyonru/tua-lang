//! Read-only pre-rename edit response. No authored file moves or writes occur
//! here, and all returned ranges refer to original source URIs.
use super::*;

impl LspServer {
    pub(super) fn adopted_file_rename_response(
        &self,
        message: &Value,
        tokens: &super::super::scheduler::RequestCancellation,
    ) -> Value {
        use tua_core::analysis::luau_spike::LuauError;
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(id, -32603, "Missing native file-move cancellation".into());
        };
        let pairs = file_renames_from_request(message)
            .into_iter()
            .map(|rename| {
                (
                    tua_core::normalize_path(rename.old_path),
                    tua_core::normalize_path(rename.new_path),
                )
            })
            .collect::<Vec<_>>();
        let mut edits = match self
            .analysis
            .adopted_file_rename_edits(&pairs, cancellation)
        {
            Ok(edits) => edits,
            Err(error) => return adopted_error(id, error),
        };

        // Marker-free Lua workspaces still provide ordinary stock Lua edits.
        // Typed paths must pass the same adoption check as open documents.
        let legacy_pairs = pairs
            .iter()
            .filter(|(old, new)| {
                !self.analysis.is_luau_path(old)
                    && !self.analysis.is_luau_path(new)
                    && self.analysis.luau_adoption_diagnostic(old).is_none()
                    && self.analysis.luau_adoption_diagnostic(new).is_none()
            })
            .collect::<Vec<_>>();
        let legacy_snapshot = (!legacy_pairs.is_empty() && self.analysis.has_legacy_projects())
            .then(|| {
                self.analysis
                    .snapshot(&self.workspace_folders, &self.settings)
            });
        if let Some(snapshot) = &legacy_snapshot {
            for (old, new) in legacy_pairs {
                edits.extend(
                    snapshot
                        .file_rename_edits(old, new)
                        .into_iter()
                        .filter(|edit| !self.analysis.is_luau_path(&edit.path)),
                );
            }
        }
        if cancellation.is_cancelled() {
            return adopted_error(id, LuauError::Cancelled);
        }
        if edits.is_empty() {
            return response(id, Value::Null);
        }
        edits.sort_by_key(|edit| {
            (
                edit.path.clone(),
                edit.span.start.line,
                edit.span.start.column,
                edit.span.end.line,
                edit.span.end.column,
            )
        });
        edits.dedup();
        if edits.windows(2).any(|pair| {
            pair[0].path == pair[1].path
                && (pair[0].span.end.line, pair[0].span.end.column)
                    > (pair[1].span.start.line, pair[1].span.start.column)
        }) {
            return adopted_error(
                id,
                LuauError::Transport("Overlapping file-move edits".into()),
            );
        }
        let mut changes = BTreeMap::<String, Vec<Value>>::new();
        for edit in edits {
            let source = if self.analysis.is_luau_path(&edit.path) {
                self.analysis.luau_source_text(&edit.path)
            } else {
                legacy_snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.source(&edit.path))
            };
            let Some(source) = source else {
                return adopted_error(
                    id,
                    LuauError::Transport("Missing authored file-move source".into()),
                );
            };
            changes
                .entry(uri_from_path(&edit.path))
                .or_default()
                .push(lsp_text_edit(edit, source));
        }
        response(id, json!({"changes": changes}))
    }
}
