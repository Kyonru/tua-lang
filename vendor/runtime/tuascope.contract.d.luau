-- Analysis contract for tuascope.lua.
export type Scope = {
  defer: (self: Scope, cleanup: () -> ...any) -> (),
  child: (self: Scope) -> Scope,
  close: (self: Scope) -> (),
  isClosed: (self: Scope) -> boolean,
}

declare Scope: {
  new: () -> Scope,
}
