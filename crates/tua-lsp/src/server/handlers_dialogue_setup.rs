//! The editor supplies its current config text. Proposals are source-only and
//! the frontend owns confirmation and applying an edit to its document.
use super::protocol::{error_response, response};
use serde_json::{json, Value};
use tua_core::config::dialogue_setup::{self, DialogueSetupValues};

pub(super) fn dialogue_setup_response(id: Value, params: &Value) -> Value {
    let result = (|| -> Result<Value, String> {
        let source = params
            .get("configText")
            .and_then(Value::as_str)
            .ok_or("Expected current configuration text")?;
        let (values, proposed) = if let Some(values) = params.get("values") {
            let values: DialogueSetupValues =
                serde_json::from_value(values.clone()).map_err(|error| error.to_string())?;
            let proposed = dialogue_setup::propose(source, &values)?;
            (values, Some(proposed))
        } else {
            (dialogue_setup::inspect(source)?, None)
        };
        let starter = params
            .get("starterId")
            .map(|value| {
                let document_id = value.as_str().ok_or("Expected a document identity")?;
                dialogue_setup::starter(&values.dialogue, document_id)
            })
            .transpose()?;
        let explicit = dialogue_setup::explicit_fields(proposed.as_deref().unwrap_or(source))?;
        Ok(json!({
            "values": values,
            "explicitFields": explicit,
            "proposedText": proposed,
            "starterSource": starter
        }))
    })();
    match result {
        Ok(value) => response(id, value),
        Err(message) => error_response(id, -32602, message),
    }
}
