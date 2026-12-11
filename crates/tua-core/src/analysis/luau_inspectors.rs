//! Static state-machine and behavior-tree previews from the shared native
//! checker. The existing InspectorItem is a presentation-neutral core model;
//! its source ranges come from exact checked constructor and binding facts.
use super::luau_project::LuauProjectAnalysis;
use super::luau_spike::{AuthoredLines, LuauBehaviorTreeInspection, LuauGameInspections};
use super::AnalysisHost;
use crate::{
    BehaviorTreeInspection, BehaviorTreeNodeInspection, InspectorItem, ProjectWorkspace,
    SourcePosition, SourceSpan, StateMachineInspection, StateMachineStateInspection,
    StateMachineTransitionInspection,
};

fn contains(span: SourceSpan, position: SourcePosition) -> bool {
    let cursor = (position.line, position.column);
    (span.start.line, span.start.column) <= cursor && cursor < (span.end.line, span.end.column)
}

fn tree_node(
    tree: &LuauBehaviorTreeInspection,
    index: usize,
    lines: &AuthoredLines<'_>,
) -> Option<BehaviorTreeNodeInspection> {
    let node = tree.nodes.get(index)?;
    Some(BehaviorTreeNodeInspection {
        kind: node.kind.clone(),
        span: lines.span(node.span)?,
        children: node
            .children
            .iter()
            .map(|child| tree_node(tree, *child, lines))
            .collect::<Option<Vec<_>>>()?,
    })
}

fn project(facts: &LuauGameInspections, lines: &AuthoredLines<'_>) -> Vec<InspectorItem> {
    let mut result = Vec::new();
    result.extend(facts.state_machines.iter().filter_map(|machine| {
        Some(InspectorItem::StateMachine(StateMachineInspection {
            name: machine.name.clone(),
            initial: machine.initial.clone(),
            span: lines.span(machine.span)?,
            name_span: lines.span(machine.name_span)?,
            states: machine
                .states
                .iter()
                .map(|state| {
                    Some(StateMachineStateInspection {
                        name: state.name.clone(),
                        initial: state.initial,
                        span: lines.span(state.span)?,
                    })
                })
                .collect::<Option<Vec<_>>>()?,
            transitions: machine
                .transitions
                .iter()
                .map(|transition| {
                    Some(StateMachineTransitionInspection {
                        event: transition.event.clone(),
                        from: transition.from.clone(),
                        wildcard_from: transition.wildcard_from,
                        to: transition.to.clone(),
                        span: lines.span(transition.span)?,
                        event_span: lines.span(transition.event_span)?,
                    })
                })
                .collect::<Option<Vec<_>>>()?,
        }))
    }));
    result.extend(facts.behavior_trees.iter().filter_map(|tree| {
        Some(InspectorItem::BehaviorTree(BehaviorTreeInspection {
            name: tree.name.clone(),
            span: lines.span(tree.span)?,
            name_span: lines.span(tree.name_span)?,
            root: match tree.root {
                Some(root) => Some(tree_node(tree, root, lines)?),
                None => None,
            },
            truncated: tree.truncated,
        }))
    }));
    result
}

impl AnalysisHost {
    /// No second analyzer or project-wide query: the exact checked revision
    /// supplies both source graph facts and all lexical local binding uses.
    pub fn adopted_inspections(
        &self,
        analysis: &LuauProjectAnalysis,
        workspace: &ProjectWorkspace,
        position: Option<SourcePosition>,
    ) -> Vec<InspectorItem> {
        if !analysis
            .analysis
            .stamp
            .matches(self.revision, &self.vfs.snapshot())
        {
            return Vec::new();
        }
        let Some(source) = self.source_text(&analysis.analysis.entry) else {
            return Vec::new();
        };
        let lines = AuthoredLines::new(source);
        let games = project(&analysis.analysis.game_inspections, &lines);
        let mut sprites = self.adopted_sprite_inspections(analysis, workspace, position);
        let Some(position) = position else {
            sprites.extend(games);
            return sprites;
        };
        sprites.extend(
            games
                .iter()
                .filter(|item| {
                    contains(item.span(), position)
                        || matches!(item, InspectorItem::BehaviorTree(tree)
                    if tree.root.as_ref().is_some_and(|root| contains(root.span, position)))
                })
                .cloned(),
        );
        if !sprites.is_empty() {
            return sprites;
        }
        // When a cursor is on a later use, find its actual upstream lexical
        // binding, not a same-spelled name in a different scope.
        let binding = analysis.analysis.value_uses.iter().find_map(|usage| {
            contains(lines.span(usage.use_span)?, position)
                .then(|| lines.span(usage.binding))
                .flatten()
        });
        let Some(binding) = binding else {
            return Vec::new();
        };
        sprites = self.adopted_sprite_inspections(analysis, workspace, None);
        sprites.extend(games);
        sprites.retain(|item| item.selection_span() == binding);
        sprites
    }
}
