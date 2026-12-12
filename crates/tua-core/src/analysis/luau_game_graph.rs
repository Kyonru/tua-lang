//! Source-owned static ECS and ObjectPool graphs from checked upstream facts.
//! These conversions do not parse source or infer a second semantic model.
use super::luau_spike::{AuthoredLines, LuauSpan};
use crate::{
    EcsAccessKind, EcsComponent, EcsComponentField, EcsComponentUse, EcsGraph, EcsInsight,
    EcsInsightKind, EcsQuery, EcsQueryKind, EcsSystem, ObjectPoolGraph, ObjectPoolGraphInsight,
    ObjectPoolGraphOperation, ObjectPoolGraphPool, ObjectPoolInsightKind, ObjectPoolOperationKind,
    SourceSpan,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const MAX_FACTS: usize = 16_384;
const MAX_TEXT: usize = 8192;

struct Source<'a> {
    text: &'a str,
    lines: AuthoredLines<'a>,
    starts: Vec<usize>,
}
impl<'a> Source<'a> {
    fn new(text: &'a str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(offset, _)| offset + 1));
        Self {
            text,
            lines: AuthoredLines::new(text),
            starts,
        }
    }
}

fn span(source: &Source<'_>, value: LuauSpan) -> Result<SourceSpan, String> {
    if value.start >= value.end {
        return Err("Empty or reversed authored game graph span".into());
    }
    source
        .lines
        .span(value)
        .ok_or_else(|| "Invalid authored game graph span".into())
}

fn optional_span(
    source: &Source<'_>,
    value: Option<LuauSpan>,
) -> Result<Option<SourceSpan>, String> {
    value.map(|value| span(source, value)).transpose()
}

fn excerpt<'a>(source: &Source<'a>, value: LuauSpan) -> Result<&'a str, String> {
    span(source, value)?;
    let start = source.starts[value.start.0 as usize] + value.start.1 as usize;
    let end = source.starts[value.end.0 as usize] + value.end.1 as usize;
    source
        .text
        .get(start..end)
        .ok_or("Invalid authored game graph text".into())
}

fn bounded(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > MAX_TEXT || value.contains('\0') {
        return Err("Game graph label exceeds authored fact bound".into());
    }
    Ok(())
}

fn consume(remaining: &mut usize, count: usize) -> Result<(), String> {
    *remaining = remaining
        .checked_sub(count)
        .ok_or("Game graph fact count exceeds bound")?;
    Ok(())
}

fn id(kind: &str, path: &Path, span: SourceSpan) -> String {
    format!(
        "{kind}:{}:{}:{}",
        path.to_string_lossy(),
        span.start.line,
        span.start.column
    )
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub(super) struct LuauPoolGraphFacts {
    pools: Vec<Pool>,
    operations: Vec<PoolOperation>,
    insights: Vec<PoolInsight>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Pool {
    name: String,
    item_type: String,
    span: LuauSpan,
    name_span: LuauSpan,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
enum PoolKind {
    Acquire,
    Release,
    Clear,
    Prewarm,
}
impl PoolKind {
    fn value(self) -> ObjectPoolOperationKind {
        match self {
            Self::Acquire => ObjectPoolOperationKind::Acquire,
            Self::Release => ObjectPoolOperationKind::Release,
            Self::Clear => ObjectPoolOperationKind::Clear,
            Self::Prewarm => ObjectPoolOperationKind::Prewarm,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Acquire => "acquire",
            Self::Release => "release",
            Self::Clear => "clear",
            Self::Prewarm => "prewarm",
        }
    }
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
struct PoolOperation {
    pool: Option<usize>,
    pool_name: String,
    kind: PoolKind,
    item_name: Option<String>,
    item_span: Option<LuauSpan>,
    span: LuauSpan,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct PoolInsight {
    acquire: usize,
    message: String,
    span: LuauSpan,
}

pub(super) fn build_pool_graph<'a>(
    facts: &BTreeMap<PathBuf, LuauPoolGraphFacts>,
    source: impl Fn(&Path) -> Option<&'a str>,
) -> Result<ObjectPoolGraph, String> {
    let mut graph = ObjectPoolGraph::default();
    let mut remaining = MAX_FACTS;
    for (path, facts) in facts {
        let owned = Source::new(source(path).ok_or("ObjectPool graph lacks admitted source")?);
        let text = &owned;
        consume(
            &mut remaining,
            facts.pools.len() + facts.operations.len() + facts.insights.len(),
        )?;
        let mut ids = Vec::new();
        for pool in &facts.pools {
            bounded(&pool.name)?;
            bounded(&pool.item_type)?;
            if excerpt(text, pool.name_span)? != pool.name {
                return Err("ObjectPool graph binding isn't authored".into());
            }
            let name_span = span(text, pool.name_span)?;
            let id = id("pool", path, name_span);
            ids.push(id.clone());
            graph.pools.push(ObjectPoolGraphPool {
                id,
                path: path.clone(),
                name: pool.name.clone(),
                item_type_label: pool.item_type.clone(),
                span: span(text, pool.span)?,
                name_span,
            });
        }
        let first_operation = graph.operations.len();
        for operation in &facts.operations {
            bounded(&operation.pool_name)?;
            if operation.item_name.is_some() != operation.item_span.is_some()
                || operation
                    .item_name
                    .as_ref()
                    .zip(operation.item_span)
                    .is_some_and(|(name, range)| {
                        bounded(name).is_err() || excerpt(text, range).ok() != Some(name.as_str())
                    })
            {
                return Err("ObjectPool graph item doesn't match authored text".into());
            }
            let pool_id = operation
                .pool
                .map(|index| {
                    ids.get(index)
                        .cloned()
                        .ok_or("ObjectPool graph operation has invalid pool ID")
                })
                .transpose()?;
            let location = span(text, operation.span)?;
            graph.operations.push(ObjectPoolGraphOperation {
                id: id(operation.kind.name(), path, location),
                path: path.clone(),
                pool_id,
                pool_name: operation.pool_name.clone(),
                kind: operation.kind.value(),
                item_name: operation.item_name.clone(),
                span: location,
                item_span: optional_span(text, operation.item_span)?,
            });
        }
        let mut seen = BTreeSet::new();
        for insight in &facts.insights {
            bounded(&insight.message)?;
            if !seen.insert(insight.acquire) || insight.acquire >= facts.operations.len() {
                return Err("ObjectPool graph insight has invalid acquisition".into());
            }
            let operation = &graph.operations[first_operation + insight.acquire];
            let location = span(text, insight.span)?;
            if operation.kind != ObjectPoolOperationKind::Acquire
                || operation.item_span != Some(location)
            {
                return Err("ObjectPool graph insight doesn't identify its acquisition".into());
            }
            graph.insights.push(ObjectPoolGraphInsight {
                id: format!("{}:unreleased", operation.id),
                kind: ObjectPoolInsightKind::UnreleasedAcquire,
                title: "Acquired object has no visible release".into(),
                message: insight.message.clone(),
                path: path.clone(),
                span: location,
                pool_id: operation.pool_id.clone().ok_or("Missing acquired pool")?,
                acquire_operation_id: operation.id.clone(),
                item_name: operation.item_name.clone().ok_or("Missing acquired item")?,
            });
        }
    }
    graph
        .pools
        .sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    Ok(graph)
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub(super) struct LuauEcsGraphFacts {
    components: Vec<Component>,
    systems: Vec<System>,
    queries: Vec<Query>,
    insights: Vec<Insight>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Component {
    identity: String,
    name: String,
    runtime_name: String,
    span: LuauSpan,
    name_span: LuauSpan,
    fields: Vec<ComponentField>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct ComponentField {
    name: String,
    #[serde(rename = "type")]
    type_label: String,
    span: LuauSpan,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
struct ComponentUse {
    reference: String,
    identity: Option<String>,
    access: Access,
    span: LuauSpan,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Access {
    Filter,
    Read,
    Write,
    ReadWrite,
    Unknown,
}
impl Access {
    fn value(self) -> EcsAccessKind {
        match self {
            Self::Filter => EcsAccessKind::Filter,
            Self::Read => EcsAccessKind::Read,
            Self::Write => EcsAccessKind::Write,
            Self::ReadWrite => EcsAccessKind::ReadWrite,
            Self::Unknown => EcsAccessKind::Unknown,
        }
    }
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
struct System {
    name: Option<String>,
    name_span: Option<LuauSpan>,
    callback_span: Option<LuauSpan>,
    span: LuauSpan,
    components: Vec<ComponentUse>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Query {
    kind: QueryKind,
    system: Option<usize>,
    name: Option<String>,
    name_span: Option<LuauSpan>,
    span: LuauSpan,
    components: Vec<ComponentUse>,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
enum QueryKind {
    System,
    Standalone,
    Reader,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct Insight {
    kind: InsightKind,
    title: String,
    message: String,
    span: LuauSpan,
    subject: Subject,
    ordinal: usize,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
enum InsightKind {
    WideQueryAllocation,
    CallbackAllocation,
    ResourceConstruction,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Subject {
    Query,
    System,
}

fn name_span(
    text: &Source<'_>,
    name: Option<&str>,
    location: Option<LuauSpan>,
) -> Result<Option<SourceSpan>, String> {
    if name.is_some() != location.is_some()
        || name.zip(location).is_some_and(|(name, location)| {
            bounded(name).is_err() || excerpt(text, location).ok() != Some(name)
        })
    {
        return Err("ECS graph binding isn't authored".into());
    }
    optional_span(text, location)
}

fn components(
    values: &[ComponentUse],
    text: &Source<'_>,
    identities: &BTreeMap<String, String>,
    remaining: &mut usize,
) -> Result<Vec<EcsComponentUse>, String> {
    consume(remaining, values.len())?;
    values
        .iter()
        .map(|value| {
            bounded(&value.reference)?;
            if excerpt(text, value.span)? != value.reference {
                return Err("ECS graph component reference isn't authored".into());
            }
            if let Some(identity) = &value.identity {
                bounded(identity)?;
            }
            Ok(EcsComponentUse {
                reference: value.reference.clone(),
                component_id: value
                    .identity
                    .as_ref()
                    .and_then(|identity| identities.get(identity))
                    .cloned(),
                access: value.access.value(),
                span: span(text, value.span)?,
            })
        })
        .collect()
}

pub(super) fn build_ecs_graph<'a>(
    facts: &BTreeMap<PathBuf, LuauEcsGraphFacts>,
    source: impl Fn(&Path) -> Option<&'a str>,
) -> Result<EcsGraph, String> {
    let mut graph = EcsGraph::default();
    let mut remaining = MAX_FACTS;
    let mut identities = BTreeMap::new();
    for (path, facts) in facts {
        let owned = Source::new(source(path).ok_or("ECS graph lacks admitted source")?);
        let text = &owned;
        consume(&mut remaining, facts.components.len())?;
        for component in &facts.components {
            bounded(&component.identity)?;
            bounded(&component.name)?;
            if component.runtime_name.len() > MAX_TEXT
                || excerpt(text, component.name_span)? != component.name
                || !component
                    .identity
                    .starts_with(&format!("{}:", path.to_string_lossy()))
            {
                return Err("ECS graph component identity isn't source-owned".into());
            }
            let name_span = span(text, component.name_span)?;
            let id = id("component", path, name_span);
            if identities
                .insert(component.identity.clone(), id.clone())
                .is_some()
            {
                return Err("Duplicate ECS component graph identity".into());
            }
            consume(&mut remaining, component.fields.len())?;
            let fields = component
                .fields
                .iter()
                .map(|field| {
                    if field.name.len() > MAX_TEXT {
                        return Err("ECS field name exceeds fact bound".into());
                    }
                    bounded(&field.type_label)?;
                    Ok(EcsComponentField {
                        name: field.name.clone(),
                        type_label: field.type_label.clone(),
                        span: span(text, field.span)?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            graph.components.push(EcsComponent {
                id,
                path: path.clone(),
                local_name: component.name.clone(),
                runtime_name: component.runtime_name.clone(),
                fields,
                span: span(text, component.span)?,
                name_span,
            });
        }
    }
    for (path, facts) in facts {
        let owned = Source::new(source(path).ok_or("ECS graph source disappeared")?);
        let text = &owned;
        consume(
            &mut remaining,
            facts.systems.len() + facts.queries.len() + facts.insights.len(),
        )?;
        let first_system = graph.systems.len();
        let first_query = graph.queries.len();
        for system in &facts.systems {
            let location = span(text, system.span)?;
            graph.systems.push(EcsSystem {
                id: id("system", path, location),
                path: path.clone(),
                name: system.name.clone(),
                name_span: name_span(text, system.name.as_deref(), system.name_span)?,
                callback_span: optional_span(text, system.callback_span)?,
                span: location,
                components: components(&system.components, text, &identities, &mut remaining)?,
            });
        }
        for query in &facts.queries {
            let location = span(text, query.span)?;
            let (kind, owner_system_id, query_id) = match (query.kind, query.system) {
                (QueryKind::System, Some(index)) if index < facts.systems.len() => {
                    let owner = &graph.systems[first_system + index];
                    (
                        EcsQueryKind::System,
                        Some(owner.id.clone()),
                        format!("{}:query", owner.id),
                    )
                }
                (QueryKind::Standalone, None) => {
                    (EcsQueryKind::Standalone, None, id("query", path, location))
                }
                (QueryKind::Reader, None) => {
                    (EcsQueryKind::Reader, None, id("reader", path, location))
                }
                _ => return Err("Invalid ECS graph query owner".into()),
            };
            graph.queries.push(EcsQuery {
                id: query_id,
                path: path.clone(),
                name: query.name.clone(),
                kind,
                owner_system_id,
                span: location,
                name_span: name_span(text, query.name.as_deref(), query.name_span)?,
                components: components(&query.components, text, &identities, &mut remaining)?,
            });
        }
        for insight in &facts.insights {
            bounded(&insight.title)?;
            bounded(&insight.message)?;
            let (kind, suffix, subject_id) = match (insight.kind, insight.subject) {
                (InsightKind::WideQueryAllocation, Subject::Query)
                    if insight.ordinal < facts.queries.len() =>
                {
                    (
                        EcsInsightKind::WideQueryAllocation,
                        "wide-query",
                        graph.queries[first_query + insight.ordinal].id.clone(),
                    )
                }
                (InsightKind::CallbackAllocation, Subject::System)
                    if insight.ordinal < facts.systems.len() =>
                {
                    (
                        EcsInsightKind::CallbackAllocation,
                        "callback-allocation",
                        graph.systems[first_system + insight.ordinal].id.clone(),
                    )
                }
                (InsightKind::ResourceConstruction, Subject::System)
                    if insight.ordinal < facts.systems.len() =>
                {
                    (
                        EcsInsightKind::ResourceConstruction,
                        "resource-construction",
                        graph.systems[first_system + insight.ordinal].id.clone(),
                    )
                }
                _ => return Err("Invalid ECS graph insight owner".into()),
            };
            graph.insights.push(EcsInsight {
                id: format!("{subject_id}:{suffix}"),
                kind,
                title: insight.title.clone(),
                message: insight.message.clone(),
                path: path.clone(),
                span: span(text, insight.span)?,
                subject_id,
            });
        }
    }
    graph
        .components
        .sort_by(|a, b| a.runtime_name.cmp(&b.runtime_name).then(a.id.cmp(&b.id)));
    Ok(graph)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn raw(line: u32, text: &str, needle: &str) -> LuauSpan {
        let start = text.find(needle).unwrap() as u32;
        LuauSpan {
            start: super::super::luau_spike::LuauBytePosition(line, start),
            end: super::super::luau_spike::LuauBytePosition(line, start + needle.len() as u32),
        }
    }

    #[test]
    fn owned_pool_graph_rejects_foreign_insight_or_fabricated_binding() {
        let lines = ["local p = objectPool({})", "local a = p:acquire()"];
        let text = lines.join("\r\n");
        let path = PathBuf::from("src/main.tua");
        let mut wire = json!({
            "pools":[{"name":"p","itemType":"{hp: number}","span":raw(0,lines[0],"objectPool({})"),"nameSpan":raw(0,lines[0],"p =")}],
            "operations":[{"pool":0,"poolName":"p","kind":"acquire","itemName":"a","itemSpan":raw(1,lines[1],"a ="),"span":raw(1,lines[1],"p:acquire()")}],
            "insights":[{"acquire":0,"message":"No visible release","span":raw(1,lines[1],"a =")}]
        });
        wire["pools"][0]["nameSpan"]["end"] = json!([0, 7]);
        wire["operations"][0]["itemSpan"]["end"] = json!([1, 7]);
        wire["insights"][0]["span"]["end"] = json!([1, 7]);
        let build = |wire| {
            let fact = serde_json::from_value(wire).unwrap();
            build_pool_graph(&BTreeMap::from([(path.clone(), fact)]), |candidate| {
                (candidate == path).then_some(text.as_str())
            })
        };
        let graph = build(wire.clone()).unwrap();
        assert_eq!(graph.pools.len(), 1);
        assert_eq!(graph.insights[0].pool_id, graph.pools[0].id);
        wire["insights"][0]["acquire"] = json!(1);
        assert!(build(wire.clone()).is_err());
        wire["insights"][0]["acquire"] = json!(0);
        wire["pools"][0]["name"] = json!("fake");
        assert!(build(wire).is_err());
    }

    #[test]
    fn owned_ecs_graph_links_exact_imported_component_identity() {
        let provider = PathBuf::from("src/defs.luau");
        let consumer = PathBuf::from("src/main.tua");
        let component_line = "local P = ECS.component(\"P\", {})";
        let query_line = "local q = world:query({C.P})";
        let identity = "src/defs.luau:0:10";
        let mut name = raw(0, component_line, "P =");
        name.end.1 = name.start.1 + 1;
        let mut query_name = raw(0, query_line, "q =");
        query_name.end.1 = query_name.start.1 + 1;
        let provider_fact = serde_json::from_value(json!({
            "components":[{"identity":identity,"name":"P","runtimeName":"P",
                "span":raw(0,component_line,"ECS.component(\"P\", {})"),"nameSpan":name,"fields":[]}],
            "systems":[],"queries":[],"insights":[]
        })).unwrap();
        let consumer_fact = serde_json::from_value(json!({
            "components":[],"systems":[],"queries":[{"kind":"standalone","system":null,
                "name":"q","nameSpan":query_name,"span":raw(0,query_line,"world:query({C.P})"),
                "components":[{"reference":"C.P","identity":identity,"access":"filter",
                    "span":raw(0,query_line,"C.P")}]}],"insights":[]
        }))
        .unwrap();
        let graph = build_ecs_graph(
            &BTreeMap::from([
                (provider.clone(), provider_fact),
                (consumer.clone(), consumer_fact),
            ]),
            |path| {
                if path == provider {
                    Some(component_line)
                } else if path == consumer {
                    Some(query_line)
                } else {
                    None
                }
            },
        )
        .unwrap();
        assert_eq!(
            graph.queries[0].components[0].component_id.as_deref(),
            Some(graph.components[0].id.as_str())
        );
    }
}
