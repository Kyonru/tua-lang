---
name: tua-semantic-resolver
description: Centralize Tua semantic behavior. Use when fixing or designing type inference, function returns, multi-return values, module export types, LOVE object methods, field-chain resolution, hover, completion, signature help, inlay hints, definitions, diagnostics, or any repeated bug where one surface was fixed but another still returns any or stale results.
---

# Tua Semantic Resolver

When a semantic bug appears in more than one editor/checker surface, solve the
resolver problem instead of patching the visible symptom.

## Diagnosis

- List every affected surface: checker, hover, completion, signature help,
  inlay hints, definition, references, rename, semantic tokens, and LSP.
- Find the shared source of truth currently used by those surfaces.
- For adopted projects route general semantic facts through the retained
  upstream Luau Frontend and shared project/session boundary. Use generated
  host definitions, trusted exact TypeId hooks and incremental source-owned
  domain facts for game intelligence. Never use the legacy SemanticModel or
  TypeEnvironment as a fallback for adopted code.
- Check whether required modules, LOVE constructors, asset helpers, multi-return
  values, or `any` fallback are involved.

## Implementation Rules

- Infer locals, function returns, receiver types, field chains, call signatures,
  and module exports in one reusable path.
- Preserve multi-return information where Lua/LOVE APIs return multiple values.
- Preserve explicit dynamic boundaries; do not insert an `any` fallback
  for an unqualified game contract. `unknown` requires real refinement.
- Treat required `.lua` modules and `.tua` modules through the same module export
  path when possible.
- Prefer adding resolver tests before LSP protocol tests.

## Project-Boundary Matrix

When a fact crosses a module boundary, cover the meaningful variants rather
than proving only the original example:

- canonical literal requires, existing exported type namespaces and erased
  type-only expressions;
- `.tua`, `.luau`, `.lua`, paired and declaration-only modules;
- direct exports and deep re-exports;
- annotated and inferred values;
- unknown and deliberate `any` boundaries, with no invented precision.

Keep source fingerprints, revisions, caches, and module indexes in agreement.
A cached current-file answer must not silently stand in for a missing
project-aware answer.

## Diagnostic Phases

Tua has fast current-file diagnostics and project-aware diagnostics. Test both
when imports or exported types are involved. The fast path should defer a
diagnostic when the required project fact is unavailable; it must not emit a
transient false error that the later project pass removes.

## Regression Shape

For each semantic fix, add tests for at least two surfaces when practical:

- core type/check behavior;
- hover or inlay hint;
- completion or signature help;
- LSP behavior if protocol conversion was touched.

If a bug was caused by duplicated inference paths, add a test that would fail if
only one surface were fixed.

After changing shared semantic or module state, run the cross-crate LSP tests
even when focused core tests pass. They exercise re-exports, cache adoption, and
diagnostic staging that core-only tests do not.

## Skill Maintenance

If this skill is stale, unclear, or missing guidance discovered while using it,
update `SKILL.md` in the same change when the update is safe and scoped.
Regenerate `agents/openai.yaml` if the name, description, or purpose changes,
then validate the skill. If updating it would distract from the user request,
note the needed skill update explicitly.
