use super::*;
use tua_core::analysis::luau_module_graph::{LuauGraphEdge, LuauGraphResolution};
use tua_core::ProjectSourceKind;

impl LspServer {
    pub(super) fn adopted_module_graph_response(
        &self,
        id: Value,
        tokens: &crate::server::scheduler::RequestCancellation,
    ) -> Value {
        let Some(cancellation) = tokens.luau.as_ref() else {
            return error_response(id, -32603, "Missing native graph cancellation".into());
        };
        let graphs = match self.analysis.luau_module_graphs(cancellation) {
            Ok(graphs) => graphs,
            Err(error) => return adopted_error(id, error),
        };
        let mut modules = Vec::new();
        let mut edges = Vec::new();
        let mut cycles = Vec::new();
        let mut inclusion_limited = false;
        let edge_range = |edge: &LuauGraphEdge| {
            lsp_range_for_source(
                self.analysis.luau_source_text(&edge.source).unwrap_or(""),
                edge.span,
            )
        };
        for graph in graphs {
            inclusion_limited |= graph.inclusion_limited;
            for node in graph.nodes.values() {
                let source_kind = match node.kind {
                    ProjectSourceKind::Lua => "lua",
                    ProjectSourceKind::Dialogue => "dialogue",
                    _ => "tua",
                };
                let exports = node.exports.iter().map(|item| {
                    let location = item.fact.location.as_ref().zip(item.origin_span).and_then(|(location, span)| {
                        let source = self.analysis.luau_source_text(&location.module)?;
                        Some((uri_from_path(&location.module), lsp_range_for_source(source, span)))
                    });
                    json!({
                        "name": item.fact.name, "type": item.fact.ty, "origin": source_kind,
                        "typeOnly": item.fact.type_only, "truncated": item.fact.truncated, "invalid": item.fact.invalid,
                        "uri": location.as_ref().map(|(uri, _)| uri),
                        "range": location.as_ref().map(|(_, range)| range)
                    })
                }).collect::<Vec<_>>();
                let inclusion = node.inclusion.as_ref().map(|(root, path)| json!({
                    "rootUri": uri_from_path(root),
                    "steps": path.iter().filter_map(|&index| {
                        let edge = graph.edges.get(index)?;
                        let LuauGraphResolution::Resolved(target) = &edge.resolution else { return None };
                        Some(json!({"sourceUri":uri_from_path(&edge.source), "targetUri":uri_from_path(target),
                            "specifier":edge.literal, "kind":if edge.type_only == Some(true) {"import"} else {"require"},
                            "range":edge_range(edge)}))
                    }).collect::<Vec<_>>()
                }));
                modules.push(json!({
                    "uri": uri_from_path(&node.path), "sourceKind":source_kind, "root":node.root, "inCycle":node.in_cycle,
                    "dependencyCount":node.outgoing, "unresolvedDependencyCount":node.unresolved,
                    "reverseDependencyCount":node.incoming, "exports":exports, "coverage":node.coverage, "inclusionPath":inclusion
                }));
            }
            for edge in &graph.edges {
                let resolution = match &edge.resolution {
                    LuauGraphResolution::Resolved(path) => {
                        json!({"status":"resolved","targetUri":uri_from_path(path)})
                    }
                    LuauGraphResolution::External(key) => json!({"status":"external","reason":key}),
                    LuauGraphResolution::Missing => json!({"status":"missing"}),
                    LuauGraphResolution::Ambiguous(candidates) => {
                        json!({"status":"duplicate","candidateUris":candidates.iter().map(|path|uri_from_path(path)).collect::<Vec<_>>() })
                    }
                    LuauGraphResolution::Invalid(reason) => {
                        json!({"status":"invalid","reason":reason})
                    }
                };
                edges.push(json!({"sourceUri":uri_from_path(&edge.source), "specifier":edge.literal,
                    "kind":if edge.type_only == Some(true) {"import"} else {"require"}, "typeOnly":edge.type_only,
                    "range":edge_range(edge),"resolution":resolution,"inCycle":edge.in_cycle}));
            }
            for cycle in &graph.cycles {
                cycles.push(json!({"id":format!("native-cycle:{}",cycles.len()), "moduleUris":cycle.iter().map(|path|uri_from_path(path)).collect::<Vec<_>>() }));
            }
        }
        if self.analysis.has_legacy_projects() {
            // During the explicit transition, merge only the independently
            // selected legacy projects, never use their facts for adopted files.
            let legacy = self.module_dependency_graph_response();
            for (key, output) in [
                ("modules", &mut modules),
                ("edges", &mut edges),
                ("cycles", &mut cycles),
            ] {
                if let Some(items) = legacy
                    .pointer(&format!("/graph/{key}"))
                    .and_then(Value::as_array)
                {
                    let is_legacy = |uri: &Value| {
                        uri.as_str()
                            .is_some_and(|uri| !self.analysis.is_luau_path(&path_from_uri(uri)))
                    };
                    output.extend(
                        items
                            .iter()
                            .filter(|item| match key {
                                "modules" => item.get("uri").is_some_and(is_legacy),
                                "edges" => item.get("sourceUri").is_some_and(is_legacy),
                                "cycles" => item
                                    .get("moduleUris")
                                    .and_then(Value::as_array)
                                    .is_some_and(|uris| uris.iter().all(is_legacy)),
                                _ => false,
                            })
                            .cloned(),
                    );
                }
            }
        }
        response(
            id,
            json!({"analysisRevision":self.analysis.revision(),"graph":{
                "modules":modules,"edges":edges,"cycles":cycles,"inclusionLimited":inclusion_limited
            }}),
        )
    }
}
