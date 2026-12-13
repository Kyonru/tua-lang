//! Module Explorer topology over checked native export and canonical require facts.
//! This does not infer types or resolve requires; those facts already belong to
//! the one retained upstream project. Graph traversal runs only on request.
use super::luau_project::LuauRequireOrigin;
use super::luau_project_config::EffectiveLuauConfig;
use super::luau_spike::{
    LuauCancellation, LuauEditorOperation, LuauError, LuauModelExport, LuauModelExportCoverage,
    LuauQuery, LuauQueryDetails, LuauRequireIssueKind, LuauStatus,
};
use crate::{AnalysisHost, ProjectSourceKind, ProjectWorkspace, SourcePosition, SourceSpan};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;

const MAX_GRAPH_MODULES: usize = 4096;
const MAX_GRAPH_EDGES: usize = 65536;
const MAX_INCLUSION_STEPS: usize = 32768;

#[derive(Clone, Debug)]
pub struct LuauModuleExport {
    pub fact: LuauModelExport,
    pub origin_span: Option<SourceSpan>,
    pub documentation: Option<String>,
}

#[derive(Clone, Debug)]
pub enum LuauGraphResolution {
    Resolved(PathBuf),
    External(String),
    Missing,
    Ambiguous(Vec<PathBuf>),
    Invalid(String),
}

#[derive(Clone, Debug)]
pub struct LuauGraphEdge {
    pub source: PathBuf,
    pub literal: String,
    pub span: SourceSpan,
    pub type_only: Option<bool>,
    pub origin: Option<LuauRequireOrigin>,
    pub canonical_runtime_key: Option<String>,
    pub resolution: LuauGraphResolution,
    pub in_cycle: bool,
}

#[derive(Clone, Debug)]
pub struct LuauGraphNode {
    pub path: PathBuf,
    pub kind: ProjectSourceKind,
    pub coverage: Option<LuauModelExportCoverage>,
    pub exports: Vec<LuauModuleExport>,
    pub root: bool,
    pub in_cycle: bool,
    pub outgoing: usize,
    pub unresolved: usize,
    pub incoming: usize,
    /// Exact shortest root path expressed as edge indexes into the graph.
    /// None is used for cycles without roots or an explicitly limited graph.
    pub inclusion: Option<(PathBuf, Vec<usize>)>,
}

#[derive(Clone, Debug, Default)]
pub struct LuauModuleGraph {
    pub nodes: BTreeMap<PathBuf, LuauGraphNode>,
    pub edges: Vec<LuauGraphEdge>,
    pub cycles: Vec<Vec<PathBuf>>,
    pub inclusion_limited: bool,
}

impl AnalysisHost {
    #[allow(clippy::too_many_arguments)]
    pub fn luau_module_graph(
        &self,
        workspace: &ProjectWorkspace,
        paths: impl IntoIterator<Item = PathBuf>,
        definitions: &str,
        config: &EffectiveLuauConfig,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<LuauModuleGraph, LuauError> {
        let mut graph = LuauModuleGraph::default();
        let owned_paths = paths.into_iter().collect::<BTreeSet<_>>();
        for path in self.luau_module_graph_paths(workspace, cancellation)? {
            if !owned_paths.contains(&path) {
                continue;
            }
            let kind = workspace.source_classification(&path);
            if !matches!(
                kind,
                ProjectSourceKind::Typed
                    | ProjectSourceKind::Declaration
                    | ProjectSourceKind::Lua
                    | ProjectSourceKind::Dialogue
            ) || workspace.is_ignored(&path)
                || self.source_text(&path).is_none()
            {
                continue;
            }
            graph.nodes.insert(
                path.clone(),
                LuauGraphNode {
                    path,
                    kind,
                    coverage: None,
                    exports: Vec::new(),
                    root: false,
                    in_cycle: false,
                    outgoing: 0,
                    unresolved: 0,
                    incoming: 0,
                    inclusion: None,
                },
            );
        }
        if graph.nodes.len() > MAX_GRAPH_MODULES {
            return Err(LuauError::InvalidInput(
                "Module Explorer exceeds the module limit".into(),
            ));
        }
        let mut edges = None;
        for node in graph.nodes.values_mut() {
            if cancellation.is_some_and(LuauCancellation::is_cancelled) {
                return Err(LuauError::Cancelled);
            }
            let result = match self.luau_editor_analysis(
                workspace,
                &node.path,
                &[LuauQuery {
                    id: "module-exports".into(),
                    position: SourcePosition { line: 1, column: 1 },
                    complete: false,
                    operation: Some(LuauEditorOperation::ModuleExports),
                    options: None,
                }],
                definitions,
                config,
                cancellation,
            ) {
                Ok(result) => result,
                // The authored parser rejected a DSL document. It remains a
                // real graph node, without invented interface/export types.
                Err(LuauError::DomainRejected(_)) => continue,
                Err(error) => return Err(error),
            };
            if result.analysis.status != LuauStatus::Checked {
                return Err(LuauError::Transport(format!(
                    "Unqualified native graph analysis: {:?}",
                    result.analysis.status
                )));
            }
            let Some(LuauQueryDetails::ModuleExports {
                export_details,
                coverage,
                ..
            }) = result
                .analysis
                .queries
                .first()
                .and_then(|query| query.details.as_ref())
            else {
                return Err(LuauError::Transport(
                    "Native module export facts missing".into(),
                ));
            };
            node.coverage = Some(*coverage);
            let luacats = result.luacats_interfaces.get(&node.path);
            let mut docs_by_origin = BTreeMap::new();
            if let Some(interface) = luacats {
                for origin in &interface.origins {
                    if let Some(docs) = origin.documentation.as_deref() {
                        docs_by_origin
                            .entry((origin.name.as_str(), origin.source.start, origin.source.end))
                            .or_insert(docs);
                    }
                }
            }
            node.exports = export_details
                .iter()
                .cloned()
                .map(|fact| {
                    let origin = fact.location.as_ref().and_then(|location| {
                        let source = self.source_text(&location.module)?;
                        let span = location.span.to_source_span(source)?;
                        Some((source, span))
                    });
                    let documentation = origin.and_then(|(source, span)| {
                        let location = fact.location.as_ref()?;
                        if docs_by_origin.is_empty() || luacats?.declaration_path != location.module
                        {
                            return None;
                        }
                        let start = crate::source_text::byte_for_position(source, span.start)?;
                        let end = crate::source_text::byte_for_position(source, span.end)?;
                        docs_by_origin
                            .get(&(fact.name.as_str(), start, end))
                            .map(|docs| (*docs).to_owned())
                    });
                    LuauModuleExport {
                        fact,
                        origin_span: origin.map(|(_, span)| span),
                        documentation,
                    }
                })
                .collect();
            if edges.is_none() {
                // The project resolver already supplies the complete set of
                // captured authored require facts, even for disconnected files.
                let mut captured = Vec::new();
                for edge in result.requires.iter() {
                    let Some(span) = self
                        .source_text(&edge.importer)
                        .and_then(|source| edge.span.to_source_span(source))
                    else {
                        continue;
                    };
                    let resolution = match edge.origin {
                        LuauRequireOrigin::Authored => {
                            LuauGraphResolution::Resolved(edge.module.analysis_path.clone())
                        }
                        _ => {
                            LuauGraphResolution::External(edge.module.canonical_runtime_key.clone())
                        }
                    };
                    captured.push(LuauGraphEdge {
                        source: edge.importer.clone(),
                        literal: edge.literal.clone(),
                        span,
                        type_only: Some(edge.type_only),
                        origin: Some(edge.origin),
                        canonical_runtime_key: Some(edge.module.canonical_runtime_key.clone()),
                        resolution,
                        in_cycle: false,
                    });
                }
                for issue in &result.analysis.unresolved_requires {
                    let Some(span) = self
                        .source_text(&issue.importer)
                        .and_then(|source| issue.span.to_source_span(source))
                    else {
                        continue;
                    };
                    let resolution = match &issue.kind {
                        LuauRequireIssueKind::Missing
                        | LuauRequireIssueKind::UnavailableHostModule => {
                            LuauGraphResolution::Missing
                        }
                        LuauRequireIssueKind::Ambiguous { candidates } => {
                            LuauGraphResolution::Ambiguous(candidates.clone())
                        }
                        LuauRequireIssueKind::HostRuntimeKeyConflict { candidate } => {
                            LuauGraphResolution::Ambiguous(vec![candidate.clone()])
                        }
                        LuauRequireIssueKind::OutsideWorkspace => {
                            LuauGraphResolution::Invalid("Module is outside the workspace".into())
                        }
                        LuauRequireIssueKind::InvalidSpecifier => {
                            LuauGraphResolution::Invalid("Invalid module specifier".into())
                        }
                    };
                    captured.push(LuauGraphEdge {
                        source: issue.importer.clone(),
                        literal: issue.literal.clone(),
                        span,
                        type_only: None,
                        origin: None,
                        canonical_runtime_key: None,
                        resolution,
                        in_cycle: false,
                    });
                }
                edges = Some(captured);
            }
        }
        graph.edges = edges
            .unwrap_or_default()
            .into_iter()
            .filter(|edge| graph.nodes.contains_key(&edge.source))
            .collect();
        if graph.edges.len() > MAX_GRAPH_EDGES {
            return Err(LuauError::InvalidInput(
                "Module Explorer exceeds the edge limit".into(),
            ));
        }
        graph.edges.sort_by_key(|edge| {
            (
                edge.source.clone(),
                edge.span.start.line,
                edge.span.start.column,
                edge.literal.clone(),
            )
        });
        graph.finish_topology(cancellation)?;
        Ok(graph)
    }
}

impl LuauModuleGraph {
    // Iterative SCCs and BFS over already-resolved native edges. Neither
    // recursive call stacks nor quadratic vectors of inclusion prefixes are
    // used while traversing a large module chain.
    fn finish_topology(
        &mut self,
        cancellation: Option<&LuauCancellation>,
    ) -> Result<(), LuauError> {
        let paths: Vec<_> = self.nodes.keys().cloned().collect();
        let ids: BTreeMap<_, _> = paths
            .iter()
            .enumerate()
            .map(|(i, path)| (path.clone(), i))
            .collect();
        let mut forward = vec![Vec::<(usize, usize)>::new(); paths.len()];
        let mut reverse = vec![Vec::<usize>::new(); paths.len()];
        for (index, edge) in self.edges.iter().enumerate() {
            let from = ids[&edge.source];
            let source = self.nodes.get_mut(&edge.source).unwrap();
            source.outgoing += 1;
            match &edge.resolution {
                LuauGraphResolution::Resolved(target) => {
                    if let Some(&to) = ids.get(target) {
                        forward[from].push((to, index));
                        reverse[to].push(from);
                    }
                }
                LuauGraphResolution::External(_) => {}
                _ => source.unresolved += 1,
            }
        }
        let cancelled = || cancellation.is_some_and(LuauCancellation::is_cancelled);
        let mut visited = vec![false; paths.len()];
        let mut order = Vec::with_capacity(paths.len());
        for start in 0..paths.len() {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut stack = vec![(start, 0usize)];
            while let Some((current, offset)) = stack.last_mut() {
                if cancelled() {
                    return Err(LuauError::Cancelled);
                }
                if let Some((target, _)) = forward[*current].get(*offset) {
                    *offset += 1;
                    if !visited[*target] {
                        visited[*target] = true;
                        stack.push((*target, 0));
                    }
                } else {
                    order.push(*current);
                    stack.pop();
                }
            }
        }
        let mut components = vec![usize::MAX; paths.len()];
        let mut cyclic = BTreeSet::new();
        let mut component_id = 0;
        for start in order.into_iter().rev() {
            if components[start] != usize::MAX {
                continue;
            }
            let mut stack = vec![start];
            let mut members = Vec::new();
            components[start] = component_id;
            while let Some(current) = stack.pop() {
                if cancelled() {
                    return Err(LuauError::Cancelled);
                }
                members.push(current);
                for &previous in &reverse[current] {
                    if components[previous] == usize::MAX {
                        components[previous] = component_id;
                        stack.push(previous);
                    }
                }
            }
            if members.len() > 1 || forward[start].iter().any(|(target, _)| *target == start) {
                cyclic.insert(component_id);
                let mut cycle = members
                    .into_iter()
                    .map(|id| paths[id].clone())
                    .collect::<Vec<_>>();
                cycle.sort();
                self.cycles.push(cycle);
            }
            component_id += 1;
        }
        self.cycles.sort();
        for (id, path) in paths.iter().enumerate() {
            let node = self.nodes.get_mut(path).unwrap();
            node.incoming = reverse[id].len();
            node.root = reverse[id].is_empty();
            node.in_cycle = cyclic.contains(&components[id]);
            for &(target, index) in &forward[id] {
                self.edges[index].in_cycle = node.in_cycle && components[id] == components[target];
            }
        }
        let mut pending = VecDeque::new();
        let mut roots = vec![None; paths.len()];
        let mut predecessors = vec![None::<(usize, usize)>; paths.len()];
        for (id, path) in paths.iter().enumerate() {
            if self.nodes[path].root {
                roots[id] = Some(id);
                pending.push_back(id);
            }
        }
        while let Some(current) = pending.pop_front() {
            if cancelled() {
                return Err(LuauError::Cancelled);
            }
            for &(target, index) in &forward[current] {
                if roots[target].is_none() {
                    roots[target] = roots[current];
                    predecessors[target] = Some((current, index));
                    pending.push_back(target);
                }
            }
        }
        let mut total_steps = 0;
        for (id, path) in paths.iter().enumerate() {
            let Some(root) = roots[id] else { continue };
            let mut cursor = id;
            let mut steps = Vec::new();
            while let Some((previous, edge)) = predecessors[cursor] {
                if total_steps + steps.len() >= MAX_INCLUSION_STEPS {
                    self.inclusion_limited = true;
                    break;
                }
                steps.push(edge);
                cursor = previous;
            }
            if cursor == root {
                total_steps += steps.len();
                steps.reverse();
                self.nodes.get_mut(path).unwrap().inclusion = Some((paths[root].clone(), steps));
            }
        }
        Ok(())
    }
}
