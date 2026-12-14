//! Read-only pre-rename edit response. No authored file moves or writes occur
//! here, and all returned ranges refer to original source URIs.
use super::*;

impl LspServer {
    pub(super) fn retained_file_rename_response(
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
            .retained_file_rename_edits(&pairs, cancellation)
        {
            Ok(edits) => edits,
            Err(error) => return adopted_error(id, error),
        };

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
            let Some(source) = self.analysis.luau_source_text(&edit.path) else {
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
