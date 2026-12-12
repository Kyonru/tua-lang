//! Compose qualified host edits into original-range native syntax recipes.
//! No second parse/solver and no generated-text matching.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::{
    validate_operations, within, LuauEmissionPart, LuauLoweringError, LuauLoweringOperation,
    LuauOperationKind, MAX_EMITTED_BYTES, MAX_OPERATIONS, MAX_SEGMENTS,
};

const MAX_COMPOSITION_DEPTH: usize = 64;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Side {
    Native,
    Host,
}

struct Recipe<'a> {
    operation: &'a LuauLoweringOperation,
    side: Side,
    children: Vec<usize>,
}

fn repeatable_identity(operation: &LuauLoweringOperation) -> bool {
    // Only an approved canonical require literal identity rewrite can be
    // replayed if a native recipe deliberately copies the literal twice.
    // No insertion, call, helper or runtime statement gains duplication
    // permission merely because a parent happened to repeat source bytes.
    operation.kind == LuauOperationKind::CanonicalRequire
        && !operation.range.is_empty()
        && matches!(
            operation.segments.as_slice(),
            [LuauEmissionPart::Generated {
                anchor: Some(anchor),
                kind: LuauOperationKind::CanonicalRequire,
                ..
            }] if anchor == &operation.range
        )
}

fn static_literal_conversion(operation: &LuauLoweringOperation) -> bool {
    matches!(
        operation.kind,
        LuauOperationKind::StringEscape | LuauOperationKind::Interpolation
    ) && matches!(
        operation.segments.as_slice(),
        [LuauEmissionPart::Generated { anchor: Some(anchor), kind, .. }]
                if anchor == &operation.range && *kind == operation.kind
    )
}

fn erasable_child(operation: &LuauLoweringOperation) -> bool {
    // A semantically qualified type-only import erasure consumes the
    // complete authored simple require statement. Its type syntax and
    // literal spelling transformations are no longer runtime operations.
    matches!(
        operation.kind,
        LuauOperationKind::EraseType | LuauOperationKind::Cast
    ) || static_literal_conversion(operation)
}

/// Combine two independently disjoint original-source plans. A nested host
/// identity edit must be applied inside the native recipe's exact source copy,
/// not to text that happens to resemble the literal in generated Lua.
///
/// Explicit cases:
/// - canonical require literal rewrites inside a copied nested expression;
/// - a canonical literal replacement supersedes a native string-escape
///   conversion of that exact same literal;
/// - a qualified type-only statement erasure consumes its contained native
///   type/literal operations (the host recipe preserves authored trivia).
///
/// Unqualified overlap, split child ranges, lost edits or duplicated runtime
/// edits are errors. Returned roots are disjoint and already source ordered.
pub fn compose_luau_operations(
    source: &str,
    native: &[LuauLoweringOperation],
    host: &[LuauLoweringOperation],
) -> Result<Vec<LuauLoweringOperation>, LuauLoweringError> {
    validate_operations(source, native)?;
    if native.len().saturating_add(host.len()) > MAX_OPERATIONS {
        return Err(LuauLoweringError::ResourceLimit(
            "combined operation count limit",
        ));
    }
    let mut host = host.to_vec();
    host.sort_by_key(|operation| (operation.range.start, operation.range.end));
    validate_operations(source, &host)?;

    // Handle the one exact-range intentional substitution before building
    // strict containment relationships. Every other equal nonempty edit
    // remains an overlap, rather than relying on arbitrary ordering.
    let native_ranges = native
        .iter()
        .enumerate()
        .filter(|(_, op)| !op.range.is_empty())
        .map(|(i, op)| ((op.range.start, op.range.end), i))
        .collect::<BTreeMap<_, _>>();
    let mut replaced = BTreeSet::new();
    for operation in &host {
        if let Some(&i) = native_ranges.get(&(operation.range.start, operation.range.end)) {
            let prior = &native[i];
            if static_literal_conversion(prior) && repeatable_identity(operation) {
                replaced.insert(i);
            } else {
                return Err(LuauLoweringError::Overlap {
                    previous: prior.range.clone(),
                    next: operation.range.clone(),
                });
            }
        }
    }

    let mut recipes = native
        .iter()
        .enumerate()
        .filter(|(i, _)| !replaced.contains(i))
        .map(|(_, operation)| Recipe {
            operation,
            side: Side::Native,
            children: Vec::new(),
        })
        .chain(host.iter().map(|operation| Recipe {
            operation,
            side: Side::Host,
            children: Vec::new(),
        }))
        .collect::<Vec<_>>();

    // Stable, original source order: same-offset insertions precede their
    // consumed interval, native insertions precede host insertions, and a
    // larger nonempty interval precedes a strictly nested smaller one.
    let mut order = (0..recipes.len()).collect::<Vec<_>>();
    order.sort_by_key(|&i| {
        let recipe = &recipes[i];
        (
            recipe.operation.range.start,
            !recipe.operation.range.is_empty(),
            Reverse(recipe.operation.range.end),
        )
    });

    let mut roots = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for i in order {
        let range = recipes[i].operation.range.clone();
        while stack
            .last()
            .is_some_and(|&parent| recipes[parent].operation.range.end <= range.start)
        {
            stack.pop();
        }
        if let Some(&parent) = stack.last() {
            let parent_range = &recipes[parent].operation.range;
            if !within(parent_range, &range) || *parent_range == range {
                return Err(LuauLoweringError::Overlap {
                    previous: parent_range.clone(),
                    next: range,
                });
            }
            // Independent plans are disjoint; a strict containment across
            // them is the only relationship needing composition.
            if recipes[parent].side == recipes[i].side {
                return Err(LuauLoweringError::Overlap {
                    previous: parent_range.clone(),
                    next: range,
                });
            }
            if stack.len() >= MAX_COMPOSITION_DEPTH {
                return Err(LuauLoweringError::ResourceLimit(
                    "operation composition depth limit",
                ));
            }
            recipes[parent].children.push(i);
        } else {
            roots.push(i);
        }
        if !range.is_empty() {
            stack.push(i);
        }
    }

    let mut budget = RenderBudget::default();
    let mut result = Vec::with_capacity(roots.len());
    for root in roots {
        let mut segments = Vec::new();
        render(root, &recipes, &mut segments, &mut budget)?;
        result.push(LuauLoweringOperation {
            kind: recipes[root].operation.kind,
            range: recipes[root].operation.range.clone(),
            segments,
        });
    }
    validate_operations(source, &result)?;
    Ok(result)
}

#[derive(Default)]
struct RenderBudget {
    segments: usize,
    bytes: usize,
}

impl RenderBudget {
    fn add(&mut self, length: usize) -> Result<(), LuauLoweringError> {
        self.segments += 1;
        self.bytes = self.bytes.saturating_add(length);
        if self.segments > MAX_SEGMENTS {
            return Err(LuauLoweringError::ResourceLimit(
                "composed operation segment count limit",
            ));
        }
        if self.bytes > MAX_EMITTED_BYTES {
            return Err(LuauLoweringError::ResourceLimit(
                "composed operation byte limit",
            ));
        }
        Ok(())
    }
}

fn append(
    segments: &mut Vec<LuauEmissionPart>,
    segment: &LuauEmissionPart,
    budget: &mut RenderBudget,
) -> Result<(), LuauLoweringError> {
    let length = match segment {
        LuauEmissionPart::SourceCopy(range) => range.len(),
        LuauEmissionPart::Generated { text, .. } => text.len(),
    };
    if length != 0 {
        // Check before cloning repeated generated text.
        budget.add(length)?;
        segments.push(segment.clone());
    }
    Ok(())
}

fn append_copy(
    segments: &mut Vec<LuauEmissionPart>,
    range: Range<usize>,
    budget: &mut RenderBudget,
) -> Result<(), LuauLoweringError> {
    append(segments, &LuauEmissionPart::SourceCopy(range), budget)
}

fn intersects(copy: &Range<usize>, child: &Range<usize>) -> bool {
    if child.is_empty() {
        // Right-biased insertion at an exact copied fragment start;
        // never duplicate an insertion at the preceding fragment end.
        copy.start <= child.start && child.start < copy.end
    } else {
        copy.start < child.end && child.start < copy.end
    }
}

fn render(
    index: usize,
    recipes: &[Recipe<'_>],
    output: &mut Vec<LuauEmissionPart>,
    budget: &mut RenderBudget,
) -> Result<(), LuauLoweringError> {
    let recipe = &recipes[index];
    if recipe.children.is_empty() {
        for part in &recipe.operation.segments {
            append(output, part, budget)?;
        }
        return Ok(());
    }

    if recipe.side == Side::Host && recipe.operation.kind == LuauOperationKind::TypeOnlyImport {
        for &child in &recipe.children {
            let child = &recipes[child];
            if child.side != Side::Native
                || !erasable_child(child.operation)
                || !child.children.is_empty()
            {
                return Err(LuauLoweringError::NestedErasureConflict {
                    parent: recipe.operation.range.clone(),
                    child: child.operation.range.clone(),
                });
            }
        }
        // The host's proven simple statement erasure owns the trivia
        // preservation recipe. Native contained type/literal transforms
        // must not reintroduce runtime bytes from the removed statement.
        for part in &recipe.operation.segments {
            append(output, part, budget)?;
        }
        return Ok(());
    }

    let mut applications = vec![0usize; recipe.children.len()];
    for part in &recipe.operation.segments {
        let LuauEmissionPart::SourceCopy(copy) = part else {
            // Native composition may have already converted a nested
            // static string literal's spelling. The host's canonical
            // literal replacement still owns that exact authored identity.
            if recipe.side == Side::Native {
                if let LuauEmissionPart::Generated {
                    anchor: Some(anchor),
                    kind: LuauOperationKind::StringEscape | LuauOperationKind::Interpolation,
                    ..
                } = part
                {
                    let first = recipe.children.partition_point(|&child| {
                        recipes[child].operation.range.start < anchor.start
                    });
                    if let Some((position, &child)) = recipe
                        .children
                        .iter()
                        .enumerate()
                        .skip(first)
                        .take_while(|(_, child)| {
                            recipes[**child].operation.range.start == anchor.start
                        })
                        .find(|(_, child)| {
                            let child = &recipes[**child];
                            child.side == Side::Host
                                && child.operation.range == *anchor
                                && repeatable_identity(child.operation)
                        })
                    {
                        applications[position] += 1;
                        render(child, recipes, output, budget)?;
                        continue;
                    }
                }
            }
            append(output, part, budget)?;
            continue;
        };
        let mut cursor = copy.start;
        // Direct children are source ordered and non-overlapping. Start
        // near the copy range rather than scanning every unrelated edit for
        // each fragment. The preceding child may intersect the copy start.
        let first = recipe
            .children
            .partition_point(|&child| recipes[child].operation.range.start < copy.start)
            .saturating_sub(1);
        for (position, &child_index) in recipe.children.iter().enumerate().skip(first) {
            let child = &recipes[child_index];
            let range = &child.operation.range;
            if range.start >= copy.end {
                break;
            }
            if !intersects(copy, range) {
                continue;
            }
            if !within(copy, range) {
                return Err(LuauLoweringError::NestedOperationSplit {
                    parent: recipe.operation.range.clone(),
                    child: range.clone(),
                    copy: copy.clone(),
                });
            }
            let count = &mut applications[position];
            *count += 1;
            if *count > 1 && !(child.side == Side::Host && repeatable_identity(child.operation)) {
                return Err(LuauLoweringError::NestedOperationDuplicated {
                    parent: recipe.operation.range.clone(),
                    child: range.clone(),
                });
            }
            append_copy(output, cursor..range.start, budget)?;
            render(child_index, recipes, output, budget)?;
            cursor = range.end;
        }
        append_copy(output, cursor..copy.end, budget)?;
    }
    for (&child, count) in recipe.children.iter().zip(applications) {
        if count == 0 {
            return Err(LuauLoweringError::NestedOperationLost {
                parent: recipe.operation.range.clone(),
                child: recipes[child].operation.range.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::luau::{
        apply_luau_operations, apply_luau_plan_with_host_operations, decode_luau_operation_plan,
        LuauGeneratedAtSource, LuauOriginAt,
    };
    use crate::LoweringKind;
    use serde_json::Value;

    fn op(
        kind: LuauOperationKind,
        range: Range<usize>,
        segments: Vec<LuauEmissionPart>,
    ) -> LuauLoweringOperation {
        LuauLoweringOperation {
            kind,
            range,
            segments,
        }
    }

    fn generated(text: &str, anchor: Range<usize>, kind: LuauOperationKind) -> LuauEmissionPart {
        LuauEmissionPart::Generated {
            text: text.into(),
            anchor: Some(anchor),
            kind,
        }
    }

    fn canonical(range: Range<usize>, text: &str) -> LuauLoweringOperation {
        op(
            LuauOperationKind::CanonicalRequire,
            range.clone(),
            vec![generated(text, range, LuauOperationKind::CanonicalRequire)],
        )
    }

    fn locate(source: &str, text: &str) -> Range<usize> {
        let start = source.find(text).unwrap();
        start..start + text.len()
    }

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../../../scripts/luau-migration/lowering/fixtures/native-host-composition-plan.json"
        )).unwrap()
    }

    fn rewrites(fixture: &Value) -> Vec<LuauLoweringOperation> {
        fixture["rewrites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|rewrite| {
                let range = rewrite["range"].as_array().unwrap();
                canonical(
                    range[0].as_u64().unwrap() as usize..range[1].as_u64().unwrap() as usize,
                    rewrite["text"].as_str().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn luau_emission_composes_canonical_require_inside_native_if_and_indexed_compound() {
        let fixture = fixture();
        let source = fixture["source"].as_str().unwrap();
        let plan =
            decode_luau_operation_plan(source, &serde_json::to_vec(&fixture["plan"]).unwrap())
                .unwrap();
        let host = rewrites(&fixture);
        // The first require literal was already converted from a Luau-only
        // escape inside the native if recipe. A source-identity rewrite must
        // supersede that exact generated anchor as well as ordinary copies.
        assert!(plan
            .operations
            .iter()
            .any(|operation| operation.segments.iter().any(|part| {
                matches!(part, LuauEmissionPart::Generated {
                kind: LuauOperationKind::StringEscape, anchor: Some(anchor), ..
            } if *anchor == host[0].range)
            })));
        let emission = apply_luau_plan_with_host_operations(source, &plan, &[], &host).unwrap();
        assert_eq!(emission.lua.code, fixture["expected"].as_str().unwrap());
        full_moon::parse_fallible(&emission.lua.code, full_moon::ast::LuaVersion::lua51())
            .into_result()
            .unwrap();
        assert!(emission
            .lua
            .code
            .starts_with("-- keep require identities\n"));
        for (operation, rewrite) in host.iter().zip(fixture["rewrites"].as_array().unwrap()) {
            let text = rewrite["text"].as_str().unwrap();
            assert_eq!(emission.lua.code.matches(text).count(), 1);
            let generated_range = locate(&emission.lua.code, text);
            assert_eq!(
                emission.origin_at_generated_byte(generated_range.start),
                Some(LuauOriginAt::Generated {
                    anchor: Some(operation.range.clone()),
                    lowering: LoweringKind::Import,
                })
            );
            let reverse = emission.generated_at_source_byte(operation.range.start);
            let import_anchors = reverse
                .into_iter()
                .filter(|origin| {
                    matches!(
                        origin,
                        LuauGeneratedAtSource::Anchored {
                            lowering: LoweringKind::Import,
                            ..
                        }
                    )
                })
                .collect::<Vec<_>>();
            assert_eq!(
                import_anchors,
                vec![LuauGeneratedAtSource::Anchored {
                    generated: generated_range,
                    lowering: LoweringKind::Import,
                }]
            );
        }
        // The complex indexed compound recipe evaluates its key once.
        assert_eq!(emission.lua.code.matches("require(\"pkg.key\")").count(), 1);
    }

    #[cfg(feature = "luau-migration-spike")]
    #[test]
    fn luau_emission_native_ffi_composes_resolved_require_identities() {
        let fixture = fixture();
        let source = fixture["source"].as_str().unwrap();
        let plan = crate::emit::luau::extract_luau_operation_plan(source).unwrap();
        let expected_plan =
            decode_luau_operation_plan(source, &serde_json::to_vec(&fixture["plan"]).unwrap())
                .unwrap();
        assert_eq!(plan, expected_plan);
        let emission =
            apply_luau_plan_with_host_operations(source, &plan, &[], &rewrites(&fixture)).unwrap();
        assert_eq!(emission.lua.code, fixture["expected"].as_str().unwrap());
    }

    #[test]
    fn luau_emission_composition_only_replays_explicit_canonical_identity() {
        let source = "abc";
        let native = [op(
            LuauOperationKind::CompoundAssignment,
            0..3,
            vec![
                LuauEmissionPart::SourceCopy(0..3),
                LuauEmissionPart::SourceCopy(0..3),
            ],
        )];
        let host = [canonical(1..2, "X")];
        let composed = compose_luau_operations(source, &native, &host).unwrap();
        let emission = apply_luau_operations(source, &composed).unwrap();
        assert_eq!(emission.lua.code, "aXcaXc");
        assert_eq!(emission.generated_at_source_byte(1).len(), 2);
        let unrepeatable = [op(
            LuauOperationKind::LuacatsAnnotation,
            1..2,
            vec![generated("X", 1..2, LuauOperationKind::LuacatsAnnotation)],
        )];
        assert!(matches!(
            compose_luau_operations(source, &native, &unrepeatable),
            Err(LuauLoweringError::NestedOperationDuplicated { .. })
        ));
    }

    #[test]
    fn luau_emission_composition_rejects_partial_split_and_lost_children() {
        let source = "abcdef";
        let native = [op(
            LuauOperationKind::IfExpression,
            0..4,
            vec![LuauEmissionPart::SourceCopy(0..4)],
        )];
        assert!(matches!(
            compose_luau_operations(source, &native, &[canonical(2..5, "X")]),
            Err(LuauLoweringError::Overlap { .. })
        ));
        let split = [op(
            LuauOperationKind::IfExpression,
            0..4,
            vec![
                LuauEmissionPart::SourceCopy(0..2),
                LuauEmissionPart::SourceCopy(2..4),
            ],
        )];
        assert!(matches!(
            compose_luau_operations(source, &split, &[canonical(1..3, "X")]),
            Err(LuauLoweringError::NestedOperationSplit { .. })
        ));
        let lost = [op(
            LuauOperationKind::IfExpression,
            0..4,
            vec![generated("new text", 0..4, LuauOperationKind::IfExpression)],
        )];
        assert!(matches!(
            compose_luau_operations(source, &lost, &[canonical(1..2, "X")]),
            Err(LuauLoweringError::NestedOperationLost { .. })
        ));
    }

    #[test]
    fn luau_emission_composition_type_only_statement_owns_contained_erasure_and_trivia() {
        let source = "local Types: --[[keep]] Schema = require(\"\\x2e/types\")\nreturn 7\n";
        let annotation = locate(source, ": --[[keep]] Schema");
        let comment = locate(source, "--[[keep]]");
        let literal = locate(source, "\"\\x2e/types\"");
        let statement = 0..source.find('\n').unwrap();
        let native = [
            op(
                LuauOperationKind::EraseType,
                annotation.clone(),
                vec![LuauEmissionPart::SourceCopy(comment.clone())],
            ),
            op(
                LuauOperationKind::StringEscape,
                literal.clone(),
                vec![generated(
                    "\"./types\"",
                    literal.clone(),
                    LuauOperationKind::StringEscape,
                )],
            ),
        ];
        let host = [op(
            LuauOperationKind::TypeOnlyImport,
            statement.clone(),
            vec![LuauEmissionPart::SourceCopy(comment.clone())],
        )];
        let composed = compose_luau_operations(source, &native, &host).unwrap();
        let emission = apply_luau_operations(source, &composed).unwrap();
        assert_eq!(emission.lua.code, "--[[keep]]\nreturn 7\n");
        assert_eq!(
            emission.origin_at_generated_byte(0),
            Some(LuauOriginAt::Copied {
                source_byte: comment.start
            })
        );
        assert!(emission.generated_at_source_byte(literal.start).is_empty());

        let unqualified_native = [op(
            LuauOperationKind::IfExpression,
            annotation.clone(),
            vec![generated(
                "unsafe",
                annotation,
                LuauOperationKind::IfExpression,
            )],
        )];
        assert!(matches!(
            compose_luau_operations(source, &unqualified_native, &host),
            Err(LuauLoweringError::NestedErasureConflict { .. })
        ));
    }

    #[test]
    fn luau_emission_composition_exact_literal_override_and_boundary_insertion() {
        let source = "return require(\"\\x2e/a\")\n";
        let literal = locate(source, "\"\\x2e/a\"");
        let native = [op(
            LuauOperationKind::StringEscape,
            literal.clone(),
            vec![generated(
                "\"./a\"",
                literal.clone(),
                LuauOperationKind::StringEscape,
            )],
        )];
        let composed =
            compose_luau_operations(source, &native, &[canonical(literal.clone(), "\"pkg.a\"")])
                .unwrap();
        let emission = apply_luau_operations(source, &composed).unwrap();
        assert_eq!(emission.lua.code, "return require(\"pkg.a\")\n");
        assert_eq!(
            emission.origin_at_generated_byte(emission.lua.code.find("\"pkg.a\"").unwrap()),
            Some(LuauOriginAt::Generated {
                anchor: Some(literal),
                lowering: LoweringKind::Import
            })
        );

        let source = "abc";
        let parent = [op(
            LuauOperationKind::IfExpression,
            0..3,
            vec![
                LuauEmissionPart::SourceCopy(0..1),
                generated(" glue ", 0..1, LuauOperationKind::IfExpression),
                LuauEmissionPart::SourceCopy(1..3),
            ],
        )];
        let insert = [op(
            LuauOperationKind::LuacatsAnnotation,
            1..1,
            vec![generated(
                "-- annotation\n",
                1..2,
                LuauOperationKind::LuacatsAnnotation,
            )],
        )];
        let composed = compose_luau_operations(source, &parent, &insert).unwrap();
        let emission = apply_luau_operations(source, &composed).unwrap();
        // At a shared copied boundary the insertion belongs to the next
        // copied fragment, never duplicated at the previous end.
        assert_eq!(emission.lua.code, "a glue -- annotation\nbc");
    }
}
