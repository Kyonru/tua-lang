use std::ops::Range;

use serde_json::{json, Value};
use tua_core::shader_graph::{
    edit_graph, operations, shader_graph, shader_graph_edit, GraphAction, ShaderGraphProject,
};

use super::protocol::{error_response, response};
use super::{uri::path_from_uri, LspServer};

impl LspServer {
    // Only query native game analysis for an explicit binding preview. Keep
    // document refresh and the per-keystroke projection independent of it.
    fn shader_consumers(&self, path: &std::path::Path, name: &str) -> Vec<String> {
        let mut sites = Vec::new();
        let Ok(token) = tua_core::analysis::luau_spike::LuauCancellation::new() else {
            return sites;
        };
        let Ok((inventory, _)) = self.analysis.retained_asset_inventory(Some(&token)) else {
            return sites;
        };
        let modules = inventory
            .assets
            .iter()
            .filter(|a| a.path == path)
            .flat_map(|a| a.references.iter().map(|r| &r.path))
            .collect::<std::collections::BTreeSet<_>>();
        for module in modules.into_iter().take(32) {
            let Ok(project) = self.analysis.luau_analysis(module, &[], &token) else {
                continue;
            };
            for send in &project.analysis.shader_sends {
                if project.shader_catalog.sends_to(send, path, name) {
                    let method = if send.color { "sendColor" } else { "send" };
                    let file = module.file_name().unwrap_or_default().to_string_lossy();
                    sites.push(format!(
                        "{file}:{} · Shader:{method}",
                        send.span.start.0 + 1
                    ));
                }
            }
        }
        sites
    }

    // Literal `Shader:send` values that seed preview inputs. Only explicit
    // preview requests query game analysis; values are never evaluated.
    fn shader_send_literals(&self, path: &std::path::Path) -> Vec<Value> {
        let mut sends = Vec::new();
        let Ok(token) = tua_core::analysis::luau_spike::LuauCancellation::new() else {
            return sends;
        };
        let Ok((inventory, _)) = self.analysis.retained_asset_inventory(Some(&token)) else {
            return sends;
        };
        let modules = inventory
            .assets
            .iter()
            .filter(|a| a.path == path)
            .flat_map(|a| a.references.iter().map(|r| &r.path))
            .collect::<std::collections::BTreeSet<_>>();
        for module in modules.into_iter().take(32) {
            let Ok(project) = self.analysis.luau_analysis(module, &[], &token) else {
                continue;
            };
            let uri = super::uri::uri_from_path(module);
            let source = match self.analysis.document_text(&uri) {
                Some(text) => text.to_string(),
                None => tua_core::input_limits::read_source(module).unwrap_or_default(),
            };
            let file = module.file_name().unwrap_or_default().to_string_lossy();
            for send in &project.analysis.shader_sends {
                let Some(name) = send.name.as_deref() else {
                    continue;
                };
                if !project.shader_catalog.sends_to(send, path, name) || sends.len() >= 256 {
                    continue;
                }
                sends.push(json!({
                    "name": name,
                    "value": send.literal(&source),
                    "color": send.color,
                    "site": format!("{file}:{}", send.span.start.0 + 1),
                }));
            }
        }
        sends
    }

    pub(super) fn shader_graph_response(&self, id: Value, params: &Value, edit: bool) -> Value {
        let Some(uri) = params.pointer("/textDocument/uri").and_then(Value::as_str) else {
            return error_response(id, -32602, "Expected a shader document URI.".into());
        };
        let path = path_from_uri(uri);
        if !uri.starts_with("file:")
            || path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_none_or(|ext| !ext.eq_ignore_ascii_case("glsl"))
        {
            return error_response(id, -32602, "Expected a .glsl document.".into());
        }
        let Some(version) = params.get("documentVersion").and_then(Value::as_i64) else {
            return error_response(id, -32602, "Expected a shader document version.".into());
        };
        let Some(source) = self
            .analysis
            .document_text(uri)
            .filter(|_| self.document_versions.get(uri) == Some(&version))
        else {
            return error_response(id, -32801, "The shader document has changed.".into());
        };
        if !edit {
            if params.get("sends").and_then(Value::as_bool) == Some(true) {
                return response(
                    id,
                    json!({"documentVersion":version,"sends":self.shader_send_literals(&path)}),
                );
            }
            if let Some(name) = params.get("consumers").and_then(Value::as_str) {
                return response(
                    id,
                    json!({"documentVersion":version,"sites":self.shader_consumers(&path,name)}),
                );
            }
        }
        let include_source =
            |path: &std::path::Path| self.analysis.shader_graph_include_source(path);
        let project = self
            .analysis
            .owning_workspace(&path)
            .map(|workspace| ShaderGraphProject {
                source_root: workspace.primary_source_root(),
                shader_path: &path,
                targets: &workspace.config().shaders.targets,
                include_source: &include_source,
            });
        let result = if edit {
            let node = params
                .get("node")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let text = |key| params.get(key).and_then(Value::as_str);
            let chain = params
                .get("chain")
                .filter(|_| text("action") == Some("chain"))
                .and_then(|value| serde_json::from_value(value.clone()).ok());
            let selection = params
                .get("selection")
                .filter(|_| text("action") == Some("remove"))
                .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok());
            let parameter = params
                .get("parameter")
                .filter(|_| text("action") == Some("parameter"))
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            let subgraph = params
                .get("subgraph")
                .filter(|_| text("action") == Some("subgraph"))
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            let action = match text("action") {
                Some("subgraph") => subgraph.as_ref().map(GraphAction::Subgraph),
                Some("parameter") => parameter.as_ref().map(GraphAction::Parameter),
                Some("remove") => selection.as_deref().map(GraphAction::Remove),
                Some("chain") => chain.as_ref().map(GraphAction::Chain),
                Some("disconnect") => Some(GraphAction::Disconnect),
                Some("startFragment") => Some(GraphAction::StartFragment),
                Some("clear") => Some(GraphAction::Clear),
                Some("connectDraft") => text("operation")
                    .zip(text("value"))
                    .map(|(operation, value)| GraphAction::ConnectDraft { operation, value }),
                Some("sample") => text("text")
                    .zip(text("arguments"))
                    .map(|(helper, arguments)| GraphAction::Sample { helper, arguments }),
                Some("presetImage") => text("preset")
                    .zip(text("port"))
                    .zip(text("from"))
                    .map(|((key, port), from)| GraphAction::PresetImage { key, port, from }),
                Some(mode @ ("wrapPreset" | "insertStage" | "resetPreset" | "replacePreset")) => {
                    text("preset").map(|key| GraphAction::Template { mode, key })
                }
                Some("preset") => text("text").map(GraphAction::Preset),
                Some("insert") => text("text").map(GraphAction::Insert),
                Some("swapInputs") => Some(GraphAction::SwapInputs),
                Some("replaceOperation") => text("operation").map(GraphAction::ReplaceOperation),
                Some("moveWire") => text("from").map(GraphAction::MoveWire),
                Some("insertWire") => text("text").map(GraphAction::InsertWire),
                Some("extract") => text("text").map(GraphAction::Extract),
                Some("renameResult") => text("text").map(GraphAction::RenameResult),
                Some("replace") => text("text").map(GraphAction::Replace),
                Some("reconnect") => text("from").map(GraphAction::Reconnect),
                Some("link") => text("from").map(GraphAction::Link),
                Some("unlink") => Some(GraphAction::Unlink),
                Some("inlineMacro") => Some(GraphAction::InlineMacro),
                _ => None,
            };
            let planned = || edit_graph(source, project.as_ref()).map_err(String::from);
            let mut changes = None;
            let mut check = None;
            let proposal = if text("action") == Some("portable") {
                tua_core::shader_graph::portable_edit(source)
                    .map(|(patch, after)| {
                        // The editor compiles the result before offering it.
                        check = tua_core::shader_graph::mobile_units(&after);
                        patch
                    })
                    .map_err(String::from)
            } else if text("action") == Some("initialize") {
                tua_core::shader_graph::initialize_edit(source).map_err(String::from)
            } else if text("action") == Some("applyTint") {
                tua_core::shader_graph::tint_edit(source).map_err(String::from)
            } else if text("action") == Some("passVarying") {
                planned().and_then(|graph| {
                    let (patch, preview) = tua_core::shader_graph::pass_varying(
                        source,
                        &graph,
                        text("from").unwrap_or_default(),
                        node,
                        text("name").unwrap_or_default(),
                    )?;
                    changes = Some(preview);
                    Ok(patch)
                })
            } else if text("action") == Some("manageVarying") {
                let Ok(request) = serde_json::from_value(params["varying"].clone()) else {
                    return error_response(id, -32602, "Expected a typed varying edit.".into());
                };
                planned().and_then(|graph| {
                    let (patch, preview) =
                        tua_core::shader_graph::manage_varying(source, &graph, &request)?;
                    changes = Some(preview);
                    Ok(patch)
                })
            } else if text("action") == Some("addVertexStage") {
                planned().and_then(|graph| {
                    let (patch, preview) =
                        tua_core::shader_graph::add_vertex_stage(source, &graph)?;
                    changes = Some(preview);
                    Ok(patch)
                })
            } else if text("action") == Some("transferConsumers") {
                let Ok(request) = serde_json::from_value(params["transfer"].clone()) else {
                    return error_response(id, -32602, "Expected typed destination IDs.".into());
                };
                match tua_core::shader_graph::transfer_consumers(
                    source,
                    node,
                    &request,
                    project.as_ref(),
                ) {
                    Ok(patch) => Ok(patch),
                    Err(reason) => return error_response(id, -32602, reason),
                }
            } else if let Some(action) = action {
                shader_graph_edit(source, node, action, project.as_ref())
            } else {
                return error_response(id, -32602, "Unknown shader graph action.".into());
            };
            let edit = match proposal {
                Ok(edit) => edit,
                Err(reason) => return error_response(id, -32602, reason),
            };
            let positions = Positions::new(source);
            let mut result = json!({
                "documentVersion": version,
                "range": positions.range(edit.bytes.clone()),
                "oldText": &source[edit.bytes],
                "newText": edit.new_text
            });
            if let Some(preview) = changes {
                result["stageChanges"] = json!(preview);
            }
            if let Some(check) = check {
                result["check"] = json!(check);
            }
            if edit.preserve_slots {
                result["preserveSlots"] = json!(true);
            }
            if !edit.mapped_nodes.is_empty() {
                // Keep the original Detach field for existing extension versions.
                let field = if subgraph.as_ref().is_some_and(|s| s.kind == "detach") {
                    "detachedNodes"
                } else {
                    "mappedNodes"
                };
                result[field] = json!(edit.mapped_nodes);
            }
            if !edit.extracted_ranges.is_empty() {
                let replacement = Positions::new(&edit.new_text);
                result["extractedRanges"] = edit
                    .extracted_ranges
                    .into_iter()
                    .map(|(id, kind, bytes)| json!({"id":id, "kind":kind, "range":replacement.range(bytes)}))
                    .collect();
            }
            if !edit.draft_ranges.is_empty() {
                let replacement = Positions::new(&edit.new_text);
                result["draftRanges"] = edit
                    .draft_ranges
                    .into_iter()
                    .map(|(index, bytes)| json!({"index":index, "range":replacement.range(bytes)}))
                    .collect();
            }
            Ok(result)
        } else if let Some(value) = params.get("previewChain") {
            let Ok(chain) = serde_json::from_value(value.clone()) else {
                return error_response(id, -32602, "Expected a typed preview chain.".into());
            };
            shader_graph(source, project.as_ref()).and_then(|graph| {
                tua_core::shader_graph::preview_chain(source, &graph, &chain)
                    .map(|text| json!({"documentVersion":version, "text":text}))
            })
        } else if let Some(value) = params.get("probe") {
            let Ok(options) =
                serde_json::from_value::<tua_core::shader_graph::ProbeOptions>(value.clone())
            else {
                return error_response(id, -32602, "Expected typed preview probe options.".into());
            };
            shader_graph(source, project.as_ref()).and_then(|graph| {
                let probe = tua_core::shader_graph::probe(source, &graph, &options)?;
                // Probe results index this version's nodes. Send stable ids.
                let node = |i: usize| graph.nodes[i].id.clone();
                Ok(json!({
                    "documentVersion": version,
                    "language": probe.language,
                    "pixel": probe.pixel,
                    "vertex": probe.vertex,
                    "desktop": probe.desktop,
                    "portable": probe.portable,
                    "canvases": probe.canvases,
                    "unset": probe.unset,
                    "tint": probe.tint,
                    "screenSize": probe.screen_size,
                    "selectors": probe.selectors.iter().map(|s| json!({
                        "node": node(s.node), "index": s.index, "type": s.ty,
                        "branch": s.branch, "loop": s.in_loop,
                        "helper": s.helper.map(node), "stage": s.stage,
                    })).collect::<Vec<_>>(),
                    "sites": probe.sites.iter().map(|s| json!({
                        "node": node(s.node), "site": s.site,
                        "helpers": s.helpers.iter().map(|&h| node(h)).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                    "refusals": probe.refusals.iter().map(|r| json!({
                        "node": node(r.node), "reason": r.reason,
                    })).collect::<Vec<_>>(),
                    "hidden": probe.hidden.iter().map(|r| json!({
                        "node": node(r.node), "reason": r.reason,
                    })).collect::<Vec<_>>(),
                    "inputs": probe.inputs.iter().map(|input| json!({
                        "node": node(input.node), "name": input.name, "type": input.ty,
                        "external": input.external, "default": input.default,
                        "divides": input.divides,
                    })).collect::<Vec<_>>(),
                    "literals": probe.literals.iter().map(|l| json!({
                        "node": node(l.node), "name": l.name, "value": l.value,
                    })).collect::<Vec<_>>(),
                }))
            })
        } else if let Some(ids) = params.get("fragment") {
            let Ok(ids) = serde_json::from_value::<Vec<String>>(ids.clone()) else {
                return error_response(id, -32602, "Expected selected shader nodes.".into());
            };
            shader_graph(source, project.as_ref()).and_then(|graph| {
                tua_core::shader_graph::fragment(&graph, source, &ids)
                    .map(|cards| json!({"documentVersion":version, "fragment":cards}))
            })
        } else {
            shader_graph(source, project.as_ref()).map(|graph| {
                let positions = Positions::new(source);
                let controls = tua_core::shader_graph::controls(source,&graph);
                let stage_link = tua_core::shader_graph::stage_link(source, &graph);
                let can_add_vertex = tua_core::shader_graph::can_add_vertex_stage(source, &graph);
                let varyings = tua_core::shader_graph::varyings(source,&graph);
                let nodes: Vec<_> = graph
                    .nodes
                    .into_iter()
                    .map(|node| {
                        json!({
                            "id": node.id,
                            "parent": node.parent,
                            "kind": node.kind,
                            "range": positions.range(node.bytes),
                            "editable": node.editable,
                            "numeric": node.numeric,
                            "operator": node.operator,
                            "function": node.function.map(|f| json!({"name":f.name, "parameter": f.parameter, "inputs": f.inputs, "inputTypes": f.input_types, "output": f.output, "reusable": f.reusable, "helper": f.helper, "outside": f.outside, "operation": f.operation, "ports": f.ports, "wireType": f.wire_type()})),
                            "callee": node.callee,
                            "parameterIndex":node.parameter_index, "results": node.results, "resultSource": node.result_source,
                            "builtin": node.builtin.map(|b| json!({"title": b.title, "inputs": b.inputs, "output": b.output})),
                            "uniform": node.uniform.map(|u| json!({"name":u.name, "type":u.ty, "external":u.external,
                                "connectable":u.connectable, "shadowed":u.shadowed, "outside":u.outside})),
                            "uniformSource": node.uniform_source,
                            "floatOwner": node.operand.map(|o| o.function),
                            "socket":node.socket,
                            "wire": node.wire.map(|wire| json!({
                                "block": wire.block, "statement": wire.statement,
                                "scalar": wire.scalar, "name": wire.name, "binding": wire.binding
                            })),
                            "expressionInput": node.expression_input,
                            "macroInvocation": node.macro_invocation && !graph.incomplete,
                            "constant": node.constant,
                            "macroType": node.macro_type,
                            "parameters": node.parameters,
                            "sealed": node.sealed
                        })
                    })
                    .collect();
                let mut result=json!({
                    "documentVersion": version,
                    "nodes": nodes,
                    "controls": controls,
                    "varyings": varyings,
                    "stageLink": stage_link,
                    "canAddVertex": can_add_vertex,
                    "diagnostics": self.current_shader_diagnostics(uri),
                    "incomplete": graph.incomplete,
                    "sourceWires": graph.lock.map(|lock| json!({
                        "line": lock.line, "directive": lock.directive, "reason": lock.reason,
                    })),
                    "truncated": graph.truncated
                });
                if params.get("includeOperations") == Some(&Value::Bool(true)) {
                    result["operations"]=json!(operations());
                    result["examples"]=json!(tua_core::shader_graph::operation_examples());
                    result["templates"]=json!(tua_core::shader_graph::templates());
                }
                result
            })
        };
        match result {
            Ok(value) => response(id, value),
            Err(message) => error_response(id, -32602, message.into()),
        }
    }
}

// Index once per projection instead of scanning whole lines for each CST span.
struct Positions(Vec<(usize, usize, usize)>);

impl Positions {
    fn new(source: &str) -> Self {
        let mut positions = Vec::with_capacity(source.len() + 1);
        let (mut line, mut column) = (0, 0);
        for (offset, character) in source.char_indices() {
            positions.push((offset, line, column));
            if character == '\n' {
                line += 1;
                column = 0;
            } else if character != '\r' {
                column += character.len_utf16();
            }
        }
        positions.push((source.len(), line, column));
        Self(positions)
    }

    fn position(&self, offset: usize) -> Value {
        let index = self.0.partition_point(|entry| entry.0 < offset);
        let (_, line, character) = self.0[index];
        json!({ "line": line, "character": character })
    }

    fn range(&self, range: Range<usize>) -> Value {
        json!({ "start": self.position(range.start), "end": self.position(range.end) })
    }
}
