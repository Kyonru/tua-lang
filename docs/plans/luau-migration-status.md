# Luau migration status

Milestones M0–M8 completed at `fa0bbe8f`. The full engineering ledger,
baseline inventory and architecture decision live in
`archive/luau-migration/` in the source repository.

The qualified revision passed the Apple silicon, native Linux x64 and
native Windows x64 editor, package and runtime gates. Intel macOS CLI and
stock LÖVE passed under Rosetta. The Intel compiler passed the adopted
editor suite in Apple silicon VS Code. Fully translated VS Code timed
out and was accepted as a qualification exception for that revision.
Local `1.0.0-alpha` packaging and installed Apple silicon qualification
were replayed at `af0e3a81`.

See [Migrate to Luau](../luau-migration.md) for upgrading or rolling back
an existing project and [Architecture](../architecture.md) for the
current analyzer and compiler.
