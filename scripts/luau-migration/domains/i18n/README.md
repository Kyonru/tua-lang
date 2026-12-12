# Adopted localization contracts

The localization model reads only configured literal Lua catalog tables and
independent authored dialogue source data. It retains those existing parsers
and catalog diagnostics, not the old general-purpose project analyzer.
Each unchanged effective VFS source version is reused. Prose and source span
changes are separate from the type-affecting wire contract, so a translation
wording edit never rebuilds or dirties the upstream Frontend.

The trusted native I18n function identity specializes a literal translation
to a string or array only when the configured fallback and every known
locale have the corresponding static shape. Computed or mixed-shape keys
keep the public gradual translation type. The ordinary upstream call still
checks argument arity and types. Missing literal keys/fields, numeric plural
counts, and unsupported literal locales are reported from the same checked
call facts. Regional locale ancestors are recognized.

The wrapper annotation contract comes from the actual global type alias
binding and the actual upstream FunctionDefinition origin. A local alias
named I18nKey with the same primitive string type cannot gain host meaning.
Separate module interfaces preserve the wrapper identity without changing
runtime source. A conservative lexical root/reverse require closure merely
selects work; it is not permission to publish a semantic fact. Unchanged
sources are not rescanned, and warm requests do not recheck any module.

Reproduce the standalone analyzer proof with the exact currently materialized
native upstream context and archive:

    E=internal/luau-migration-evidence
    python3 scripts/luau-migration/domains/i18n/verify.py \
      --deps "$E/m1/deps" --native-libs "$E/m2/native-libs/static" \
      --context "$E/m2/game-catalogs/audio/repro/context" \
      --evidence "$E/m5/i18n-repro"

This includes real inferred string/array and gradual types, ordinary bad
argument/arity checks, bad key/placeholder/plural/locale controls, resolved
local and imported wrappers, lexical shadow aliases, a cold/warm query and
a shape-only catalog edit. The edit invalidates the actual dependent
translation modules but not an unrelated ordinary module.

The production CLI/runtime verifier is independent:

    python3 scripts/luau-migration/domains/i18n/verify_cli.py \
      --tua target/release/tua --out "$E/m5/i18n-cli" \
      --puc51 "$E/m0/projects/deps/lua-5.1.5/src/lua" \
      --luajit "$E/m0/projects/luajit-runner"

It exercises actual generated Lua against stock PUC Lua 5.1 and the stock
LÖVE-linked LuaJIT runtime, including regional fallback, nil and mixed values,
plural formatting, source-prose fallback and the explicit canonical require.
It checks the unused runtime and synthetic configuration-output collision
boundaries as well.
