//! Incremental lexical usage ranking of actual upstream completion candidates.
//! Preserve the established receiver/call/member/proximity preference without
//! invoking the legacy usage scanner, resolver or any additional type check.
use crate::analysis::luau_spike::{
    LuauCompletionEntryKind, LuauMemberUses, LuauQueryResult, LuauRequireScan,
};
use crate::{CompletionAdaptiveStats, SourcePosition};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX_PROJECT_MEMBER_USES: usize = 65_536;

#[derive(Debug, Default)]
pub(super) struct MemberUsageIndex {
    files: BTreeMap<PathBuf, LuauMemberUses>,
    members: BTreeMap<String, u32>,
    receivers: BTreeMap<String, BTreeMap<String, u32>>,
    calls: BTreeMap<String, u32>,
    limited: bool,
}

fn adjust<K: Ord>(map: &mut BTreeMap<K, u32>, key: K, adding: bool) {
    if adding {
        *map.entry(key).or_default() += 1;
    } else if let Some(count) = map.get_mut(&key) {
        *count -= 1;
        if *count == 0 {
            map.remove(&key);
        }
    }
}

fn proximity_score(line: u32, cursor: usize) -> u32 {
    let line = line as usize + 1;
    let distance = line.abs_diff(cursor);
    if distance > 50 {
        0
    } else {
        (50 - distance + usize::from(line <= cursor) * 10) as u32
    }
}

impl MemberUsageIndex {
    fn adjust_uses(&mut self, uses: &LuauMemberUses, adding: bool) {
        for usage in uses.iter() {
            let name = &usage.member.name;
            adjust(&mut self.members, name.clone(), adding);
            if usage.call {
                adjust(&mut self.calls, name.clone(), adding);
            }
            if let Some(receiver) = &usage.receiver {
                if adding {
                    adjust(
                        self.receivers.entry(receiver.name.clone()).or_default(),
                        name.clone(),
                        true,
                    );
                } else if let Some(members) = self.receivers.get_mut(&receiver.name) {
                    adjust(members, name.clone(), false);
                    if members.is_empty() {
                        self.receivers.remove(&receiver.name);
                    }
                }
            }
        }
    }

    /// Cached scans share immutable Arc identities. Check only inventory and
    /// pointer identity on a new source revision; subtract/add changed rows.
    /// Generated interface rows have already been removed at the boundary.
    pub(super) fn synchronize(&mut self, scans: &BTreeMap<PathBuf, LuauRequireScan>) {
        if scans.values().any(|scan| scan.member_usage_limited)
            || scans
                .values()
                .map(|scan| scan.member_uses.len())
                .sum::<usize>()
                > MAX_PROJECT_MEMBER_USES
        {
            *self = Self {
                limited: true,
                ..Self::default()
            };
            return;
        }
        self.limited = false;
        let stale = self
            .files
            .iter()
            .filter_map(|(path, uses)| {
                (!scans
                    .get(path)
                    .is_some_and(|scan| Arc::ptr_eq(uses, &scan.member_uses)))
                .then_some(path.clone())
            })
            .collect::<Vec<_>>();
        for path in stale {
            if let Some(uses) = self.files.remove(&path) {
                self.adjust_uses(&uses, false);
            }
        }
        for (path, scan) in scans {
            if !self.files.contains_key(path) {
                self.adjust_uses(&scan.member_uses, true);
                self.files
                    .insert(path.clone(), Arc::clone(&scan.member_uses));
            }
        }
    }

    pub(super) fn rank(
        &self,
        query: &mut LuauQueryResult,
        entry: &Path,
        position: SourcePosition,
        statistics: &CompletionAdaptiveStats,
    ) {
        let Some(context) = query.member_context.as_ref() else {
            return;
        };
        if self.limited {
            // This is an optional non-semantic ranking signal. Candidate
            // identities/types remain the actual upstream result and the
            // resource omission is explicit, not a fake complete ranking.
            query.usage_ranking_limited = true;
        }
        let receiver = context.receiver.as_ref().map(|token| token.name.as_str());
        let adaptive_key = context
            .receiver
            .as_ref()
            .filter(|_| !statistics.is_empty())
            .map(|token| {
                (
                    CompletionAdaptiveStats::file_scope_hash(entry),
                    std::slice::from_ref(&token.name),
                )
            });
        let mut proximity = BTreeMap::<&str, u32>::new();
        if let Some(uses) = self.files.get(entry) {
            for usage in uses.iter() {
                // The member currently being completed is already counted as
                // an authored project use. Do not additionally boost it for
                // proximity to its own cursor, over other nearby uses.
                if context.span.start <= usage.member.span.start
                    && usage.member.span.end <= context.span.end
                {
                    continue;
                }
                *proximity.entry(&usage.member.name).or_default() +=
                    proximity_score(usage.member.span.start.0, position.line);
            }
        }
        for (label, fact) in &mut query.completion_metadata {
            if fact.kind != LuauCompletionEntryKind::Property {
                continue;
            }
            let member = self.members.get(label).copied().unwrap_or_default();
            let call = self.calls.get(label).copied().unwrap_or_default();
            let by_receiver = receiver
                .and_then(|name| self.receivers.get(name))
                .and_then(|members| members.get(label))
                .copied()
                .unwrap_or_default();
            let contextual = by_receiver * 1000
                + call * 200
                + member * 50
                + proximity.get(label.as_str()).copied().unwrap_or_default();
            let adaptive = adaptive_key.map_or(0, |(file, receiver)| {
                u32::try_from(statistics.score(file, receiver, label)).unwrap_or(u32::MAX)
            });
            let usage = contextual.saturating_add(adaptive);
            if usage == 0 {
                continue;
            }
            let documentation =
                u32::from(fact.documentation.is_some() || fact.documentation_symbol.is_some()) * 4;
            let precise = query
                .completions
                .get(label)
                .and_then(Option::as_deref)
                .is_some_and(|detail| {
                    let lower = detail.to_ascii_lowercase();
                    !lower.contains("any") && !lower.contains("unknown")
                });
            fact.usage_score = usage
                .saturating_add(documentation + u32::from(precise) * 2 + u32::from(fact.callable));
        }
    }
}
