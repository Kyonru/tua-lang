//! Cache only already-published, qualified native editor presentation
//! results. No additional semantic facts are produced here; a new source,
//! dependency, policy or cursor must go through the retained upstream checker.
use std::collections::VecDeque;

use serde::Serialize;
use serde_json::Value;

use super::{configuration::WorkspaceSettings, LspServer};

const MAX_ENTRIES: usize = 32;
const MAX_APPROXIMATE_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CacheStats {
    hits: usize,
    misses: usize,
    entries: usize,
    approximate_bytes: usize,
}

#[derive(PartialEq)]
struct Policy {
    revision: u64,
    settings: WorkspaceSettings,
    snippets: bool,
    label_details: bool,
}

impl Policy {
    fn matches(&self, server: &LspServer) -> bool {
        self.revision == server.analysis.revision()
            && self.settings == server.settings
            && self.snippets == server.client_completion_snippets
            && self.label_details == server.client_completion_label_details
    }
}

#[derive(PartialEq)]
pub(super) struct RequestKey {
    epoch: u64,
    generation: u64,
    version: i64,
    params: Value,
}

struct Entry {
    key: RequestKey,
    result: Value,
    weight: usize,
}

#[derive(Default)]
pub(super) struct NativeResponseCache {
    policy: Option<Policy>,
    epoch: u64,
    entries: VecDeque<Entry>,
    stats: CacheStats,
}

impl NativeResponseCache {
    fn clear(&mut self) {
        self.entries.clear();
        self.stats.entries = 0;
        self.stats.approximate_bytes = 0;
        self.policy = None;
        self.epoch = self.epoch.saturating_add(1);
    }

    pub(super) fn invalidate_revision(&mut self, revision: u64) {
        if self
            .policy
            .as_ref()
            .is_some_and(|policy| policy.revision != revision)
        {
            self.clear();
        }
    }

    fn sync_policy(&mut self, server: &LspServer) {
        if self
            .policy
            .as_ref()
            .is_none_or(|policy| !policy.matches(server))
        {
            self.clear();
            self.policy = Some(Policy {
                revision: server.analysis.revision(),
                settings: server.settings.clone(),
                snippets: server.client_completion_snippets,
                label_details: server.client_completion_label_details,
            });
        }
    }

    pub(super) fn key(
        &mut self,
        server: &LspServer,
        params: &Value,
        generation: u64,
        version: i64,
    ) -> RequestKey {
        self.sync_policy(server);
        RequestKey {
            epoch: self.epoch,
            generation,
            version,
            params: params.clone(),
        }
    }

    pub(super) fn get(&mut self, key: &RequestKey) -> Option<Value> {
        let Some(index) = self.entries.iter().position(|entry| &entry.key == key) else {
            self.stats.misses = self.stats.misses.saturating_add(1);
            return None;
        };
        let entry = self.entries.remove(index).expect("existing memo entry");
        let result = entry.result.clone();
        self.entries.push_back(entry);
        self.stats.hits = self.stats.hits.saturating_add(1);
        Some(result)
    }

    pub(super) fn store(&mut self, server: &LspServer, key: RequestKey, result: &Value) {
        if result.get("isIncomplete").and_then(Value::as_bool) != Some(false)
            || result.get("usageRankingLimited").and_then(Value::as_bool) != Some(false)
            || !result.get("items").is_some_and(Value::is_array)
        {
            // Only ordinary native lists carry the ranking qualification
            // marker. Domain-specialized or incomplete/limited lists may
            // gain more project facts as another module is checked.
            // Never memoize those, errors or stale policy.
            return;
        }
        self.store_qualified(server, key, result);
    }

    /// Caller is the scheduler after actual ordinary checked native
    /// definition publication, with the producer's explicit qualification.
    /// Domain navigation, null and omitted targets are never admitted.
    pub(super) fn store_definition(&mut self, server: &LspServer, key: RequestKey, result: &Value) {
        let location = |value: &Value| {
            value.get("uri").and_then(Value::as_str).is_some()
                && value.get("range").is_some_and(Value::is_object)
        };
        if !location(result)
            && !result
                .as_array()
                .is_some_and(|items| !items.is_empty() && items.iter().all(location))
        {
            return;
        }
        self.store_qualified(server, key, result);
    }

    pub(super) fn store_inlay_hints(
        &mut self,
        server: &LspServer,
        key: RequestKey,
        result: &Value,
    ) {
        if result.is_array() {
            self.store_qualified(server, key, result);
        }
    }

    fn store_qualified(&mut self, server: &LspServer, key: RequestKey, result: &Value) {
        self.sync_policy(server);
        if key.epoch != self.epoch {
            return;
        }
        let weight = approximate_json_bytes(&key.params)
            .saturating_add(approximate_json_bytes(result))
            .saturating_add(std::mem::size_of::<Entry>());
        if weight > MAX_APPROXIMATE_BYTES {
            return;
        }
        if let Some(index) = self.entries.iter().position(|entry| entry.key == key) {
            let old = self.entries.remove(index).expect("existing memo entry");
            self.stats.approximate_bytes -= old.weight;
        }
        while self.entries.len() >= MAX_ENTRIES
            || self.stats.approximate_bytes.saturating_add(weight) > MAX_APPROXIMATE_BYTES
        {
            let old = self.entries.pop_front().expect("bounded memo eviction");
            self.stats.approximate_bytes -= old.weight;
        }
        self.entries.push_back(Entry {
            key,
            result: result.clone(),
            weight,
        });
        self.stats.entries = self.entries.len();
        self.stats.approximate_bytes += weight;
    }

    pub(super) fn stats(&self) -> CacheStats {
        self.stats.clone()
    }
}

// Charge both structural allocation and string bytes, not only a serialized
// payload length. This is a conservative approximate memory budget.
fn approximate_json_bytes(value: &Value) -> usize {
    let own = std::mem::size_of::<Value>() + 64;
    own.saturating_add(match value {
        Value::String(value) => value.capacity(),
        Value::Array(values) => values.iter().fold(0usize, |size, value| {
            size.saturating_add(approximate_json_bytes(value))
        }),
        Value::Object(values) => values.iter().fold(0usize, |size, (key, value)| {
            size.saturating_add(key.capacity())
                .saturating_add(std::mem::size_of::<String>())
                .saturating_add(approximate_json_bytes(value))
        }),
        _ => 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn presentation_memo_bounds_and_rejects_unqualified_lists() {
        let server = LspServer::default();
        let mut cache = NativeResponseCache::default();
        for cursor in 0..40 {
            let key = cache.key(&server, &json!({"cursor": cursor}), 1, 1);
            cache.store(
                &server,
                key,
                &json!({
                    "isIncomplete": false, "usageRankingLimited": false,
                    "items":[{"label":"actual-shaped-list"}]
                }),
            );
        }
        assert_eq!(cache.stats().entries, MAX_ENTRIES);
        let oldest = cache.key(&server, &json!({"cursor":0}), 1, 1);
        assert!(cache.get(&oldest).is_none());
        let newest = cache.key(&server, &json!({"cursor":39}), 1, 1);
        assert!(cache.get(&newest).is_some());

        for result in [
            json!({"isIncomplete":true,"usageRankingLimited":false,"items":[]}),
            json!({"isIncomplete":false,"usageRankingLimited":true,"items":[]}),
            json!({"isIncomplete":false,"items":[]}),
            json!({"isIncomplete":false,"usageRankingLimited":false,"items":[
                {"label":"x".repeat(MAX_APPROXIMATE_BYTES)}
            ]}),
        ] {
            let key = cache.key(&server, &json!({"cursor":40}), 1, 1);
            cache.store(&server, key, &result);
            let repeated = cache.key(&server, &json!({"cursor":40}), 1, 1);
            assert!(cache.get(&repeated).is_none());
        }
        assert!(cache.stats().approximate_bytes <= MAX_APPROXIMATE_BYTES);
        cache.invalidate_revision(server.analysis.revision() + 1);
        assert_eq!(cache.stats().entries, 0);
        assert_eq!(cache.stats().approximate_bytes, 0);
    }
}
