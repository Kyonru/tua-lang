//! Owned static game inspector facts from checked host constructor identities.
//! Source coordinates refer to the exact revision's authored source only.
use super::{AuthoredLines, LuauSpan};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauGameInspections {
    pub state_machines: Vec<LuauStateMachineInspection>,
    pub behavior_trees: Vec<LuauBehaviorTreeInspection>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauStateMachineInspection {
    pub name: String,
    pub initial: String,
    pub span: LuauSpan,
    pub name_span: LuauSpan,
    pub states: Vec<LuauMachineState>,
    pub transitions: Vec<LuauMachineTransition>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauMachineState {
    pub name: String,
    pub span: LuauSpan,
    pub initial: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauMachineTransition {
    pub event: String,
    pub from: Vec<String>,
    pub wildcard_from: bool,
    pub to: String,
    pub span: LuauSpan,
    pub event_span: LuauSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuauBehaviorTreeInspection {
    pub name: String,
    pub span: LuauSpan,
    pub name_span: LuauSpan,
    pub root: Option<usize>,
    pub nodes: Vec<LuauBehaviorTreeNode>,
    pub truncated: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LuauBehaviorTreeNode {
    pub kind: String,
    pub span: LuauSpan,
    pub children: Vec<usize>,
}

fn contained(parent: LuauSpan, child: LuauSpan) -> bool {
    parent.start <= child.start && child.end <= parent.end
}

pub(super) fn validate_game_inspections(
    facts: &LuauGameInspections,
    lines: &AuthoredLines<'_>,
    maximum: usize,
) -> bool {
    fn consume(remaining: &mut usize, count: usize) -> bool {
        match remaining.checked_sub(count) {
            Some(value) => {
                *remaining = value;
                true
            }
            None => false,
        }
    }

    fn tree_nodes(tree: &LuauBehaviorTreeInspection, lines: &AuthoredLines<'_>) -> bool {
        if tree.root.is_none() {
            return tree.nodes.is_empty();
        }
        if tree.root != Some(0) || tree.nodes.is_empty() || tree.nodes.len() > 1000 {
            return false;
        }
        // Native pre-order nodes have unique parent edges, each child index
        // strictly after its parent. Validate every edge and depth before
        // the ordinary inspector projection recursively consumes the tree.
        let mut depths = vec![None; tree.nodes.len()];
        depths[0] = Some(0usize);
        for (index, node) in tree.nodes.iter().enumerate() {
            let Some(depth) = depths[index] else {
                return false;
            };
            if depth > 64
                || !lines.contains(node.span)
                || !matches!(
                    node.kind.as_str(),
                    "dynamic"
                        | "action"
                        | "condition"
                        | "wait"
                        | "sequence"
                        | "selector"
                        | "reactiveSequence"
                        | "reactiveSelector"
                        | "parallelAll"
                        | "parallelAny"
                        | "invert"
                        | "repeatN"
                )
            {
                return false;
            }
            for &child in &node.children {
                let Some(child_node) = tree.nodes.get(child) else {
                    return false;
                };
                if child <= index
                    || depths[child].is_some()
                    || !contained(node.span, child_node.span)
                {
                    return false;
                }
                depths[child] = Some(depth + 1);
            }
        }
        true
    }

    let valid_name = |name: &str| name.len() <= 1024 * 1024;
    let mut remaining = maximum;
    for machine in &facts.state_machines {
        if !consume(
            &mut remaining,
            1 + machine.states.len() + machine.transitions.len(),
        ) || machine.name.is_empty()
            || !valid_name(&machine.name)
            || !valid_name(&machine.initial)
            || !lines.contains(machine.span)
            || !lines.contains(machine.name_span)
            || !contained(machine.span, machine.name_span)
            || !machine.states.iter().all(|state| {
                valid_name(&state.name)
                    && lines.contains(state.span)
                    && contained(machine.span, state.span)
                    && state.initial == (state.name == machine.initial)
            })
            || !machine.transitions.iter().all(|transition| {
                consume(&mut remaining, transition.from.len())
                    && valid_name(&transition.event)
                    && valid_name(&transition.to)
                    && transition.from.iter().all(|from| valid_name(from))
                    && lines.contains(transition.span)
                    && lines.contains(transition.event_span)
                    && contained(machine.span, transition.span)
                    && contained(transition.span, transition.event_span)
            })
        {
            return false;
        }
    }
    for tree in &facts.behavior_trees {
        if !consume(&mut remaining, 1 + tree.nodes.len())
            || tree.name.is_empty()
            || !valid_name(&tree.name)
            || !lines.contains(tree.span)
            || !lines.contains(tree.name_span)
            || !contained(tree.span, tree.name_span)
            || !tree_nodes(tree, lines)
        {
            return false;
        }
        // setRoot may supply an actual later source expression. Do not
        // incorrectly require the root to be within the declaration span.
    }
    true
}
