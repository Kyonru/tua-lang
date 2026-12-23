-- Analysis contract for tuascope.lua.
export type Scope = {
  defer: (self: Scope, cleanup: () -> ...any) -> (),
  spawn: <T>(self: Scope, factory: (Scope) -> T) -> T,
  spawnBatch: <P, T>(self: Scope, placements: { P }, create: (P) -> T, dispose: (T) -> ...any) -> { life: Scope, items: { T } },
  child: (self: Scope) -> Scope,
  close: (self: Scope) -> (),
  isClosed: (self: Scope) -> boolean,
}

declare Scope: {
  new: () -> Scope,
}
