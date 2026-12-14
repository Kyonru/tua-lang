//! Owned static call hierarchy identities and source-backed sites from the
//! retained upstream frontend. A call edge never relies on name matching.

use super::super::{
    transport, AuthoredLines, LuauBytePosition, LuauError, LuauProjectInput, LuauSnapshotStamp,
    LuauSpan,
};
use crate::SourcePosition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;

const MAX_CALL_SITES: usize = 512;
const MAX_PREPARE_ITEMS: usize = 64;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LuauCallHierarchyKind {
    Function,
    Method,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauCallHierarchyItem {
    pub module: PathBuf,
    pub name: String,
    pub kind: LuauCallHierarchyKind,
    pub range: LuauSpan,
    pub selection_range: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauCallHierarchyEdge {
    pub item: LuauCallHierarchyItem,
    pub from_ranges: Vec<LuauSpan>,
}

fn encloses(outer: LuauSpan, inner: LuauSpan) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

fn source_for_item<'a>(
    item: &LuauCallHierarchyItem,
    input: &'a LuauProjectInput<'a>,
    stamp: &LuauSnapshotStamp,
) -> Result<&'a str, LuauError> {
    if stamp.source_version(&item.module) != input.snapshot.source_version(&item.module)
        || stamp.source_version(&item.module).is_none()
        || input
            .source_overrides
            .iter()
            .any(|source| source.module == item.module)
    {
        return Err(transport(
            "Call hierarchy item is outside the authored snapshot",
        ));
    }
    let source = input
        .snapshot
        .source(&item.module)
        .ok_or_else(|| transport("Call hierarchy item source is absent"))?;
    if item.name.is_empty()
        || item.name.len() > 8192
        || item.name.starts_with("__TuaM1Domain")
        || item.range.start >= item.range.end
        || item.selection_range.start >= item.selection_range.end
        || !encloses(item.range, item.selection_range)
    {
        return Err(transport("Invalid native call hierarchy item identity"));
    }
    let lines = AuthoredLines::new(source);
    if !lines.contains(item.range) || !lines.contains(item.selection_range) {
        return Err(transport("Invalid native call hierarchy item range"));
    }
    Ok(source)
}

pub(super) fn validate_prepare_items(
    items: &[LuauCallHierarchyItem],
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    if items.len() > MAX_PREPARE_ITEMS {
        return Err(transport(
            "Native call hierarchy prepare result exceeds bound",
        ));
    }
    let mut identities = BTreeSet::new();
    for item in items {
        source_for_item(item, input, stamp)?;
        if !identities.insert((&item.module, item.selection_range)) {
            return Err(transport("Duplicate native call hierarchy item"));
        }
    }
    Ok(())
}

pub(super) fn validate_hierarchy_edges(
    selected: Option<&LuauCallHierarchyItem>,
    calls: &[LuauCallHierarchyEdge],
    omission: Option<&str>,
    incoming: bool,
    position: SourcePosition,
    input: &LuauProjectInput<'_>,
    stamp: &LuauSnapshotStamp,
) -> Result<(), LuauError> {
    if let Some(reason) = omission {
        if selected.is_none() && calls.is_empty() && !reason.is_empty() && reason.len() <= 8192 {
            return Ok(());
        }
        return Err(transport(
            "Unqualified call hierarchy returned source facts",
        ));
    }
    let selected = selected.ok_or_else(|| transport("Missing selected native hierarchy item"))?;
    let selected_source = source_for_item(selected, input, stamp)?;
    let cursor = LuauBytePosition::from_source_position(selected_source, position)
        .ok_or_else(|| transport("Invalid call hierarchy selection position"))?;
    if selected.module != input.entry
        || cursor < selected.selection_range.start
        || selected.selection_range.end < cursor
        || calls.len() > MAX_CALL_SITES
    {
        return Err(transport("Unexpected native call hierarchy selection"));
    }
    let mut identities = BTreeSet::new();
    let mut count = 0usize;
    let selected_lines = AuthoredLines::new(selected_source);
    for call in calls {
        let source = source_for_item(&call.item, input, stamp)?;
        let caller_lines = incoming.then(|| AuthoredLines::new(source));
        let lines = caller_lines.as_ref().unwrap_or(&selected_lines);
        let range = if incoming {
            call.item.range
        } else {
            selected.range
        };
        count = count.saturating_add(call.from_ranges.len());
        if call.from_ranges.is_empty()
            || count > MAX_CALL_SITES
            || !identities.insert((&call.item.module, call.item.selection_range))
            || call.from_ranges.iter().any(|site| {
                site.start >= site.end || !encloses(range, *site) || !lines.contains(*site)
            })
            || call
                .from_ranges
                .windows(2)
                .any(|pair| pair[0].end > pair[1].start)
        {
            return Err(transport("Invalid native call hierarchy call sites"));
        }
    }
    Ok(())
}
